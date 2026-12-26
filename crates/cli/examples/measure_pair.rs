//! Measure the pinned M1 pair. See docs/testing/m1-measurements.md.
//! The parent keeps the samples. Each timing or memory run gets a fresh child.
#![forbid(unsafe_code)]

use crossbeam_channel::{Receiver, Sender, bounded};
use rattle_tools_host::{
    self as host, Event, FilePosition, ItemKind, Limits, Lookup, PairFile,
    PairFile::{Caller, Provider},
    PairRoot, Pass, PassStatus, PublishError, Session, Severity,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::io::{self, BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{self, Child, Command, Stdio};
use std::time::{Duration, Instant};
use std::{env, fs, thread};
use url::Url;

const BASE: &str = include_str!("../../../fixtures/m1/a/src/lib.rt");
const SPEC: &str = include_str!("../../../fixtures/m1/a/specs/Lib.antt");
const WAIT: Duration = Duration::from_secs(5);

fn nanos(start: Instant) -> u64 {
    start
        .elapsed()
        .as_nanos()
        .try_into()
        .expect("a single measurement below 584 years")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum Fault {
    Canceled,
    Missing,
    Stale,
    Incorrect,
}

#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct Failure {
    fault: Fault,
    detail: String,
}

type Result<T> = std::result::Result<T, Failure>;

impl Fault {
    fn at(self, detail: impl Into<String>) -> Failure {
        Failure {
            fault: self,
            detail: detail.into(),
        }
    }
}

impl From<io::Error> for Failure {
    fn from(e: io::Error) -> Self {
        Fault::Missing.at(e.to_string())
    }
}

fn require(ok: bool, detail: &str) -> Result<()> {
    if ok {
        Ok(())
    } else {
        Err(Fault::Incorrect.at(detail))
    }
}

// The driver has exactly one outstanding operation. A different ID or
// publication is a failure even if the answer we wanted follows it.
pub(crate) fn check(want: &Value, got: &Value) -> std::result::Result<(), Fault> {
    if got == want {
        return Ok(());
    }
    if got.get("id") != want.get("id") {
        return Err(Fault::Stale);
    }
    match got.pointer("/error/code").and_then(Value::as_i64) {
        Some(-32800) => return Err(Fault::Canceled),
        Some(-32801) => return Err(Fault::Stale),
        _ => {}
    }
    if want["method"] == "textDocument/publishDiagnostics" {
        let (expected, actual) = (&want["params"], &got["params"]);
        if expected.get("version") != actual.get("version") || expected["uri"] != actual["uri"] {
            return Err(Fault::Stale);
        }
        if let (Some(a), Some(b)) = (
            expected["diagnostics"].as_array(),
            actual["diagnostics"].as_array(),
        ) && a.iter().zip(b).any(|(x, y)| x.get("data") != y.get("data"))
        {
            return Err(Fault::Stale);
        }
    }
    Err(Fault::Incorrect)
}

pub(crate) fn p95(values: &[u64]) -> Option<u64> {
    let mut sorted = values.to_vec();
    sorted.sort_unstable();
    // ceil(0.95 * n) = n - floor(n / 20), without multiplication.
    sorted
        .get((sorted.len() - sorted.len() / 20).checked_sub(1)?)
        .copied()
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
enum Step {
    OpenProvider,
    OpenCaller,
    Definition,
    Dot,
    Completion,
    Restore,
    Break,
    Remove,
    Undo,
    CloseProvider,
    CloseCaller,
}

use Step::*;

const WARM: [Step; 5] = [Definition, Completion, Break, Remove, Undo];

struct Fixture {
    dot: String,
    broken: String,
}

impl Fixture {
    fn new() -> Self {
        let mut dot = BASE.to_owned();
        dot.replace_range(740..751, "");
        let mut broken = BASE.to_owned();
        broken.replace_range(634..643, "");
        Self { dot, broken }
    }
    fn text(&self, step: Step) -> &str {
        match step {
            Dot => &self.dot,
            Break => &self.broken,
            Remove => &SPEC[..150],
            OpenProvider | Undo => SPEC,
            OpenCaller | Restore => BASE,
            _ => unreachable!("only opens and changes carry text"),
        }
    }
}

impl Step {
    fn file(self) -> PairFile {
        match self {
            OpenProvider | Remove | Undo | CloseProvider => Provider,
            _ => Caller,
        }
    }
    fn query(self) -> bool {
        matches!(self, Definition | Completion)
    }
}

// Use a unique sequence number for every request and every new text,
// including reopen. An unchanged caller keeps its version during Remove.
#[derive(Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
struct Revision {
    caller_open: u64,
    provider_open: u64,
    caller_version: Option<i32>,
    provider_version: Option<i32>,
}

impl Revision {
    fn advance(&mut self, step: Step, seq: i32) {
        match step {
            OpenCaller => self.caller_open += 1,
            OpenProvider => self.provider_open += 1,
            Definition | Completion => return,
            _ => {}
        }
        let version = (!matches!(step, CloseCaller | CloseProvider)).then_some(seq);
        match step.file() {
            Caller => self.caller_version = version,
            Provider => self.provider_version = version,
        }
    }
    fn read(s: &host::Snapshot) -> Self {
        Self {
            caller_open: s.open_generation(Caller),
            provider_open: s.open_generation(Provider),
            caller_version: s.version(Caller),
            provider_version: s.version(Provider),
        }
    }
}

// Library side. Only the call to the production API is timed in the worker.
// Validation, measurements of the worker and the control pipe are outside it.
#[derive(Serialize, Deserialize)]
struct Tick {
    seq: i32,
    step: Step,
    revision: Revision,
}

#[derive(Serialize, Deserialize)]
struct Receipt {
    seq: i32,
    elapsed_ns: u64,
    revision: Revision,
}

fn library_step(session: &mut Session, input: &Fixture, tick: Tick) -> Result<Receipt> {
    let Tick {
        seq,
        step,
        revision,
    } = tick;
    let file = step.file();
    let start = Instant::now();
    let event = match step {
        OpenProvider | OpenCaller => Event::Open {
            file,
            version: seq,
            text: input.text(step).into(),
        },
        CloseProvider | CloseCaller => Event::Close(file),
        Definition | Completion => Event::Refresh,
        _ => Event::Change {
            file,
            version: seq,
            text: input.text(step).into(),
        },
    };
    let snapshot = session
        .apply(event)
        .map_err(|e| Fault::Incorrect.at(e.to_string()))?;
    let work = if step.query() {
        session.work()
    } else {
        session
            .take_background()
            .ok_or_else(|| Fault::Missing.at("missing revision"))?
    };
    let completed = work.run(|s, _| {
        if step == CloseCaller {
            return None;
        }
        let analysis = host::analyze(s.input(), Limits::default());
        let at = FilePosition {
            target: s.input().target(),
            file: Caller.id(),
            byte: 740,
        };
        let jump = (step == Definition).then(|| analysis.definition(at));
        let items = (step == Completion).then(|| analysis.complete(at));
        Some((analysis, jump, items))
    });
    let result = session.publish(completed, |x| x).map_err(|e| match e {
        PublishError::Cancelled => Fault::Canceled.at("library publication"),
        PublishError::ContentModified => Fault::Stale.at("library publication"),
    })?;
    let elapsed_ns = nanos(start);
    let observed = Revision::read(&snapshot);
    if observed != revision || !session.is_current(snapshot.stamp()) {
        return Err(Fault::Stale.at(format!("expected {revision:?}, got {observed:?}")));
    }
    let caller = match step {
        Dot | Completion => input.dot.as_str(),
        Break => input.broken.as_str(),
        _ => BASE,
    };
    let provider = if step == Remove { &SPEC[..150] } else { SPEC };
    require(
        snapshot.input().caller().text().ok() == Some(caller)
            && snapshot.input().provider().text().ok() == Some(provider),
        "wrong library sources",
    )?;
    if let Some((analysis, jump, items)) = result {
        require(
            analysis.input() == snapshot.input(),
            "wrong analysis snapshot",
        )?;
        for entry in analysis.coverage().passes() {
            let expected = if step == Break && entry.pass == Pass::Bodies {
                PassStatus::InvalidSource
            } else {
                PassStatus::Complete
            };
            require(entry.status == expected, "wrong pass coverage")?;
        }
        let expected: &[(&str, Pass, u32, u32)] = match step {
            Break => &[("syntax.expectedExpression", Pass::Bodies, 634, 635)],
            Remove => &[
                ("spec.missingMember", Pass::References, 376, 382),
                ("spec.missingMember", Pass::References, 740, 746),
            ],
            _ => &[],
        };
        let d = analysis.diagnostics();
        require(
            d.len() == expected.len()
                && d.iter().zip(expected).all(|(item, &want)| {
                    let x = &item.diagnostic;
                    item.file == Caller.id()
                        && x.severity == Severity::Error
                        && (x.code, item.origin, x.span.start(), x.span.end()) == want
                }),
            "incorrect library diagnostics",
        )?;
        if let Some(answer) = jump {
            require(
                answer.coverage.is_complete()
                    && matches!(answer.value,Lookup::Exact(loc)
              if loc.file==Provider.id() && (loc.span.start(),loc.span.end())==(161,167)),
                "wrong library definition",
            )?;
        }
        if let Some(answer) = items {
            require(
                answer.coverage.is_complete()
                    && matches!(answer.value.as_slice(),[item]
              if item.name=="larger" && (item.replacement.start(),item.replacement.end())==(740,740)),
                "wrong library completion",
            )?;
        }
    }
    Ok(Receipt {
        seq,
        elapsed_ns,
        revision: observed,
    })
}

fn library_worker(root: &Path) -> Result<()> {
    let mut session =
        Session::new(PairRoot::open(root).map_err(|e| Fault::Missing.at(e.to_string()))?);
    let fixture = Fixture::new();
    let mut input = io::stdin().lock();
    let mut output = io::stdout().lock();
    write_frame(&mut output, &json!({"ready":true}))?;
    while let Some(frame) = read_frame(&mut input)? {
        let tick = serde_json::from_value(frame).map_err(|e| Fault::Incorrect.at(e.to_string()))?;
        write_frame(
            &mut output,
            &json!(library_step(&mut session, &fixture, tick)),
        )?;
    }
    Ok(())
}

// Deliberately narrow transport for the two known child programs. Bound
// frame and queue sizes, reads, writes and completion of the shutdown.
pub(crate) fn read_frame(input: &mut impl BufRead) -> Result<Option<Value>> {
    let mut line = String::new();
    if input.take(128).read_line(&mut line)? == 0 {
        return Ok(None);
    }
    let n = line
        .strip_prefix("Content-Length: ")
        .and_then(|s| s.strip_suffix("\r\n"))
        .filter(|s| s.bytes().all(|c| c.is_ascii_digit()))
        .and_then(|s| s.parse::<usize>().ok())
        .filter(|n| (1..=65536).contains(n))
        .ok_or_else(|| Fault::Incorrect.at("invalid or oversized frame"))?;
    let mut end = [0; 2];
    input.read_exact(&mut end)?;
    require(&end == b"\r\n", "unexpected frame header")?;
    let mut bytes = vec![0; n];
    input.read_exact(&mut bytes)?;
    serde_json::from_slice(&bytes)
        .map(Some)
        .map_err(|e| Fault::Incorrect.at(e.to_string()))
}

fn write_frame(out: &mut impl Write, value: &Value) -> io::Result<()> {
    let bytes = serde_json::to_vec(value)?;
    write!(out, "Content-Length: {}\r\n\r\n", bytes.len())?;
    out.write_all(&bytes)?;
    out.flush()
}

struct Pipe {
    child: Child,
    send: Option<Sender<Value>>,
    recv: Receiver<Result<Option<Value>>>,
}

impl Drop for Pipe {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Pipe {
    fn start(mut cmd: Command) -> Result<Self> {
        let mut child = cmd.stdin(Stdio::piped()).stdout(Stdio::piped()).spawn()?;
        let mut input = child.stdin.take().unwrap();
        let mut output = BufReader::new(child.stdout.take().unwrap());
        let (send, requests) = bounded(1);
        let (replies, recv) = bounded(2);
        let pipe = Self {
            child,
            send: Some(send),
            recv,
        };
        thread::Builder::new().spawn(move || {
            for value in requests {
                if write_frame(&mut input, &value).is_err() {
                    break;
                }
            }
        })?;
        thread::Builder::new().spawn(move || {
            loop {
                let reply = read_frame(&mut output);
                let end = !matches!(reply, Ok(Some(_)));
                if replies.send(reply).is_err() || end {
                    break;
                }
            }
        })?;
        Ok(pipe)
    }

    fn send(&self, value: Value) -> Result<()> {
        self.send
            .as_ref()
            .unwrap()
            .send_timeout(value, WAIT)
            .map_err(|_| Fault::Missing.at("blocked or closed input"))
    }
    fn receive(&self) -> Result<Option<Value>> {
        self.recv
            .recv_timeout(WAIT)
            .map_err(|_| Fault::Missing.at("response timeout or closed channel"))?
    }
    fn next(&self) -> Result<Value> {
        self.receive()?
            .ok_or_else(|| Fault::Missing.at("child exited before reply"))
    }
    fn expect(&self, want: &Value) -> Result<()> {
        let got = self.next()?;
        check(want, &got).map_err(|f| f.at(format!("expected {want}, received {got}")))
    }
    fn finish(mut self) -> Result<()> {
        self.send.take();
        require(self.receive()?.is_none(), "extra frame after shutdown")?;
        let start = Instant::now();
        loop {
            if let Some(exit) = self.child.try_wait()? {
                return require(exit.success(), "unsuccessful child exit");
            }
            if start.elapsed() >= WAIT {
                return Err(Fault::Missing.at("shutdown timed out"));
            }
            thread::sleep(Duration::from_millis(1));
        }
    }
}

// Wire expectations come from the five reviewed cases in fixtures/m1.
// Compare the whole envelope, including the URI and UTF-16 end position.
struct Uris {
    root: Url,
    caller: Url,
    provider: Url,
}

fn uri(path: &Path) -> Result<Url> {
    Url::from_file_path(path).map_err(|_| Fault::Incorrect.at("expected an absolute local path"))
}

fn span(line: u32, start: u32, end: u32) -> Value {
    json!({"start":{"line":line,"character":start},"end":{"line":line,"character":end}})
}

fn notice(method: &str, params: Value) -> Value {
    json!({"jsonrpc":"2.0","method":method,"params":params})
}

fn reply(id: i32, result: Value) -> Value {
    json!({"jsonrpc":"2.0","id":id,"result":result})
}

fn report(uri: &Url, version: Option<i32>, items: Vec<Value>) -> Value {
    let mut params = json!({"uri":uri,"diagnostics":items});
    if let Some(v) = version {
        params["version"] = json!(v);
    }
    notice("textDocument/publishDiagnostics", params)
}

impl Uris {
    fn new(root: &Path) -> Result<Self> {
        Ok(Self {
            root: uri(root)?,
            caller: uri(&root.join(Caller.path()))?,
            provider: uri(&root.join(Provider.path()))?,
        })
    }
    fn initialize(&self, pipe: &Pipe) -> Result<()> {
        pipe.send(
            json!({"jsonrpc":"2.0","id":0,"method":"initialize","params":{
            "rootUri":self.root,"capabilities":{"textDocument":{"publishDiagnostics":{
                "dataSupport":true,"versionSupport":true}}}}}),
        )?;
        pipe.expect(&reply(
            0,
            json!({
                "serverInfo":{"name":"rattle-tools","version":env!("CARGO_PKG_VERSION")},
                "capabilities":{"definitionProvider":true,"textDocumentSync":1,
                    "positionEncoding":"utf-16","completionProvider":{"triggerCharacters":["."]}}
            }),
        ))?;
        pipe.send(notice("initialized", json!({})))
    }
    fn request(&self, fixture: &Fixture, step: Step, seq: i32) -> Value {
        let (uri, language) = match step.file() {
            Caller => (&self.caller, "rattle"),
            Provider => (&self.provider, "antt"),
        };
        match step {
            Definition | Completion => {
                let method = if step == Definition {
                    "textDocument/definition"
                } else {
                    "textDocument/completion"
                };
                json!({"jsonrpc":"2.0","method":method,"id":seq,"params":{
                    "textDocument":{"uri":uri},"position":{"line":25,"character":29}}})
            }
            OpenCaller | OpenProvider => notice(
                "textDocument/didOpen",
                json!({"textDocument":{
                "uri":uri,"version":seq,"languageId":language,"text":fixture.text(step)}}),
            ),
            CloseCaller | CloseProvider => {
                notice("textDocument/didClose", json!({"textDocument":{"uri":uri}}))
            }
            _ => notice(
                "textDocument/didChange",
                json!({"textDocument":{"uri":uri,"version":seq},
                "contentChanges":[{"text":fixture.text(step)}]}),
            ),
        }
    }

    fn expected(&self, t: &Tick) -> Vec<Value> {
        let r = t.revision;
        let item = |code: &str, message: &str, range: Value| {
            json!({
                "code":code,"message":message,"severity":1,"source":"rattle-tools","data":r,"range":range
            })
        };
        let missing = |line| {
            item(
                "spec.missingMember",
                "No public specification member with this name",
                span(line, 29, 35),
            )
        };
        let errors = match t.step {
            Definition => {
                return vec![reply(
                    t.seq,
                    json!({"uri":self.provider,"range":span(7,11,17)}),
                )];
            }
            Completion => {
                return vec![reply(
                    t.seq,
                    json!({"isIncomplete":true,"items":[{
                        "label":"larger","insertTextFormat":1,"textEdit":{"newText":"larger","range":span(25,29,29)}
                    }]}),
                )];
            }
            Break => vec![item(
                "syntax.expectedExpression",
                "Expected an argument before this comma",
                span(19, 8, 9),
            )],
            Remove => vec![missing(15), missing(25)],
            _ => vec![],
        };
        // Close has its own unversioned clear. The live provider report
        // immediately precedes the caller report even on an empty Undo.
        let mut frames = Vec::new();
        if r.provider_version.is_some() || t.step == CloseProvider {
            frames.push(report(&self.provider, r.provider_version, vec![]));
        }
        if r.caller_version.is_some() || t.step == CloseCaller {
            frames.push(report(&self.caller, r.caller_version, errors));
        }
        frames
    }
}

#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
enum Engine {
    Library,
    Stdio,
}

struct Options {
    root: PathBuf,
    server: PathBuf,
    samples: usize,
    cycles: usize,
}

struct Run {
    engine: Engine,
    pipe: Pipe,
    fixture: Fixture,
    uris: Uris,
    seq: i32,
    revision: Revision,
}

impl Run {
    fn start(options: &Options, engine: Engine) -> Result<(Self, Instant)> {
        let uris = Uris::new(&options.root)?;
        let fixture = Fixture::new();
        let mut cmd = match engine {
            Engine::Library => {
                let mut cmd = Command::new(env::current_exe()?);
                cmd.arg("--library-worker").arg(&options.root);
                cmd
            }
            Engine::Stdio => {
                let mut cmd = Command::new(&options.server);
                cmd.args(["lsp", "--pair"]);
                cmd
            }
        };
        cmd.env_clear();
        let start = Instant::now();
        let pipe = Pipe::start(cmd)?;
        match engine {
            Engine::Library => pipe.expect(&json!({"ready":true}))?,
            Engine::Stdio => uris.initialize(&pipe)?,
        }
        Ok((
            Self {
                engine,
                pipe,
                fixture,
                uris,
                seq: 0,
                revision: Revision::default(),
            },
            start,
        ))
    }

    fn perform(&mut self, step: Step) -> Result<u64> {
        self.seq += 1;
        self.revision.advance(step, self.seq);
        let tick = Tick {
            step,
            seq: self.seq,
            revision: self.revision,
        };
        let answer = match self.engine {
            Engine::Library => self.library(&tick),
            Engine::Stdio => self.stdio(&tick),
        };
        answer.map_err(|mut error| {
            error.detail = format!(
                "{:?} {step:?}, step {} at {:?}. {}",
                self.engine, self.seq, self.revision, error.detail
            );
            error
        })
    }

    fn library(&self, t: &Tick) -> Result<u64> {
        self.pipe.send(json!(t))?;
        let response: Result<Receipt> = serde_json::from_value(self.pipe.next()?)
            .map_err(|e| Fault::Incorrect.at(e.to_string()))?;
        let r = response?;
        if r.seq != t.seq || r.revision != t.revision {
            return Err(Fault::Stale.at("worker returned an earlier revision"));
        }
        Ok(r.elapsed_ns)
    }

    fn stdio(&self, t: &Tick) -> Result<u64> {
        let expected = self.uris.expected(t);
        let start = Instant::now();
        self.pipe
            .send(self.uris.request(&self.fixture, t.step, t.seq))?;
        for value in expected {
            self.pipe.expect(&value)?;
        }
        Ok(nanos(start))
    }

    fn finish(self) -> Result<()> {
        if self.engine == Engine::Stdio {
            self.pipe
                .send(json!({"jsonrpc":"2.0","id":-1,"method":"shutdown","params":null}))?;
            self.pipe.expect(&reply(-1, Value::Null))?;
            self.pipe.send(notice("exit", Value::Null))?;
        }
        self.pipe.finish()
    }

    fn record(&self, phase: &str, iteration: usize, step: Step, ns: u64) -> Result<()> {
        emit(
            json!({"type":"time","engine":self.engine,"phase":phase,"iteration":iteration,
            "step":step,"seq":self.seq,"revision":self.revision,"ns":ns}),
        )
    }
}

fn timing(options: &Options, engine: Engine) -> Result<Value> {
    let (mut run, start) = Run::start(options, engine)?;
    for step in [OpenProvider, OpenCaller, Definition] {
        run.perform(step)?;
    }
    let cold = nanos(start);
    run.record("cold", 0, Definition, cold)?;
    let mut samples = WARM.map(|_| Vec::with_capacity(options.samples));
    for iteration in 0..=options.samples {
        for step in [
            Definition, Dot, Completion, Restore, Break, Restore, Remove, Undo,
        ] {
            let ns = run.perform(step)?;
            if let Some(i) = WARM.iter().position(|&s| s == step) {
                let phase = if iteration == 0 { "warmup" } else { "warm" };
                run.record(phase, iteration, step, ns)?;
                if iteration != 0 {
                    samples[i].push(ns);
                }
            }
        }
    }
    run.finish()?;
    let mut warm = json!({});
    for (step, values) in WARM.into_iter().zip(samples) {
        if values.len() != options.samples || values.len() < 100 {
            return Err(Fault::Missing.at(format!("short set for {step:?}")));
        }
        warm[format!("{step:?}")] = json!({"count":values.len(),"p95Ns":p95(&values)});
    }
    Ok(json!({"coldNs":cold,"warm":warm}))
}

// RSS includes the allocator and shared pages. Record the observed high
// water mark separately when the platform reports one.
#[derive(Serialize, Clone, Copy)]
#[serde(rename_all = "camelCase")]
struct Resident {
    rss_bytes: u64,
    high_water_bytes: Option<u64>,
}

fn kib(s: &str) -> Result<u64> {
    s.parse::<u64>()
        .ok()
        .filter(|v| *v > 0)
        .and_then(|v| v.checked_mul(1024))
        .ok_or_else(|| Fault::Missing.at("missing or invalid RSS"))
}

#[cfg(target_os = "linux")]
fn resident(pid: u32) -> Result<Resident> {
    let status = fs::read_to_string(format!("/proc/{pid}/status"))?;
    let field = |key: &str| {
        let line = status
            .lines()
            .find_map(|s| s.strip_prefix(key))
            .and_then(|s| s.strip_suffix(" kB"))
            .ok_or_else(|| Fault::Missing.at(format!("missing {key}")))?;
        kib(line.trim())
    };
    Ok(Resident {
        rss_bytes: field("VmRSS:")?,
        high_water_bytes: Some(field("VmHWM:")?),
    })
}

#[cfg(target_os = "macos")]
fn resident(pid: u32) -> Result<Resident> {
    let output = Command::new("/bin/ps")
        .env_clear()
        .env("LC_ALL", "C")
        .args(["-o", "rss=", "-p", &pid.to_string()])
        .output()?;
    if !output.status.success() {
        return Err(Fault::Missing.at("ps failed"));
    }
    Ok(Resident {
        rss_bytes: kib(String::from_utf8_lossy(&output.stdout).trim())?,
        high_water_bytes: None,
    })
}

#[cfg(not(any(target_os = "macos", target_os = "linux")))]
fn resident(_: u32) -> Result<Resident> {
    Err(Fault::Missing.at("no RSS probe for this operating system"))
}

fn memory(options: &Options, engine: Engine) -> Result<Value> {
    let (mut run, _) = Run::start(options, engine)?;
    let pid = run.pipe.child.id();
    let mut peak = 0;
    let mut high_water = None;
    let mut checkpoint = |iteration: usize, phase: &str| -> Result<u64> {
        let r = resident(pid)?;
        peak = peak.max(r.rss_bytes);
        high_water = high_water.max(r.high_water_bytes);
        emit(
            json!({"type":"memory","engine":engine,"pid":pid,"iteration":iteration,"phase":phase,"resident":r}),
        )?;
        Ok(r.rss_bytes)
    };
    let initial = checkpoint(0, "initial")?;
    let mut retained = initial;
    for iteration in 1..=options.cycles {
        for step in [OpenProvider, OpenCaller, Remove] {
            run.perform(step)?;
        }
        checkpoint(iteration, "dirty")?;
        run.perform(CloseProvider)?;
        run.perform(CloseCaller)?;
        retained = checkpoint(iteration, "closed")?;
    }
    run.finish()?;
    let method = if cfg!(target_os = "linux") {
        "/proc/PID/status VmRSS and VmHWM"
    } else {
        "/bin/ps -o rss= -p PID"
    };
    Ok(
        json!({"method":method,"cycles":options.cycles,"initialBytes":initial,"finalBytes":retained,
        "changeBytes":i128::from(retained)-i128::from(initial),"sampledPeakBytes":peak,"highWaterBytes":high_water,
        "logicalSourceLoads":2+2*options.cycles}),
    )
}

fn count(value: &std::ffi::OsStr) -> Result<usize> {
    value
        .to_str()
        .and_then(|s| s.parse().ok())
        .filter(|n| (100..=10000).contains(n))
        .ok_or_else(|| Fault::Incorrect.at("samples and cycles must be between 100 and 10000"))
}

impl Options {
    fn parse(args: &[std::ffi::OsString]) -> Result<Self> {
        let usage = "expected --root DIR --server FILE --samples N --cycles N";
        require(args.len() == 8, usage)?;
        let mut root = None;
        let mut server = None;
        let mut samples = None;
        let mut cycles = None;
        for [flag, value] in args.as_chunks::<2>().0 {
            match flag.to_str() {
                Some("--root") if root.is_none() => root = Some(PathBuf::from(value)),
                Some("--server") if server.is_none() => server = Some(fs::canonicalize(value)?),
                Some("--samples") if samples.is_none() => samples = Some(count(value)?),
                Some("--cycles") if cycles.is_none() => cycles = Some(count(value)?),
                _ => return Err(Fault::Incorrect.at(usage)),
            }
        }
        let root = root.unwrap();
        require(
            fs::symlink_metadata(&root)?.is_dir(),
            "use a real fixture directory",
        )?;
        let root = root.canonicalize()?;
        let server = server.unwrap();
        require(
            server.is_file() && !server.starts_with(&root),
            "use a trusted executable outside the fixture",
        )?;
        let saved = PairRoot::open(&root)
            .map_err(|e| Fault::Missing.at(e.to_string()))?
            .read();
        require(
            saved.caller().text().ok() == Some(BASE) && saved.provider().text().ok() == Some(SPEC),
            "expected the unmodified M1 pair",
        )?;
        Ok(Self {
            root,
            server,
            samples: samples.unwrap(),
            cycles: cycles.unwrap(),
        })
    }
}

// One full pass schedules each of the six non-nested bodies on this pair.
// This is a fixture check, not a counter for speculative background work.
fn bodies(text: &str) -> usize {
    host::parse_rattle(text, Limits::default())
        .items()
        .iter()
        .filter(|item| item.kind == ItemKind::Function && item.body.is_some())
        .count()
}

fn run(options: Options) -> Result<Value> {
    let inputs = Fixture::new();
    let counts = [BASE, &inputs.dot, &inputs.broken].map(bodies);
    require(counts == [6, 6, 6], "changed fixture body count")?;
    emit(
        json!({"type":"run","schema":1,"os":env::consts::OS,"arch":env::consts::ARCH,
        "debugAssertions":cfg!(debug_assertions),"samples":options.samples,"cycles":options.cycles,
        "fixture":"m1/a","sourceBytes":[BASE.len(),SPEC.len()],"logicalLoadsPerTimingSession":2,
        "bodiesPerFullAnalysis":{"Base":counts[0],"Dot":counts[1],"Break":counts[2]}}),
    )?;
    let mut measurements = json!({});
    for (name, engine) in [("library", Engine::Library), ("stdio", Engine::Stdio)] {
        measurements[name] = timing(&options, engine)?;
    }
    for (name, engine) in [("library", Engine::Library), ("stdio", Engine::Stdio)] {
        measurements[name]["memory"] = memory(&options, engine)?;
    }
    Ok(measurements)
}

fn emit(value: Value) -> Result<()> {
    let mut out = io::stdout().lock();
    writeln!(out, "{value}")?;
    out.flush()?;
    Ok(())
}

fn main() {
    let args: Vec<_> = env::args_os().skip(1).collect();
    if let [mode, root] = args.as_slice()
        && mode == "--library-worker"
    {
        if let Err(error) = library_worker(Path::new(root)) {
            eprintln!("{}", error.detail);
            process::exit(1);
        }
        return;
    }
    let result = Options::parse(&args).and_then(run);
    let mut counts = json!({"canceled":0,"missing":0,"stale":0,"incorrect":0});
    let ok = result.is_ok();
    let summary = match result {
        Ok(data) => json!({"type":"summary","complete":true,"failures":counts,"measurements":data}),
        Err(error) => {
            counts[json!(error.fault).as_str().unwrap()] = json!(1);
            json!({"type":"summary","complete":false,"failures":counts,"failure":error})
        }
    };
    if emit(summary).is_err() || !ok {
        process::exit(1);
    }
}
