//! Test-only stdio relay for a disposable copy of fixtures/m1/a.
//! Build with cargo build --locked -p rattle-tools --example delay_proxy.
//! See docs/testing/m1-editors.md before running. Traces include full text.
use crossbeam_channel::{Sender, bounded};
use serde::Deserialize;
use serde_json::{Value, json};
use std::io::{self, BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{self, Command, Stdio};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use std::{env, fs, thread};
use url::Url;

const BASE: &str = include_str!("../../../fixtures/m1/a/src/lib.rt");
const SPEC: &str = include_str!("../../../fixtures/m1/a/specs/Lib.antt");
const CALLER: &str = "src/lib.rt";
const PROVIDER: &str = "specs/Lib.antt";
const MAX_FRAME: usize = 4 * 1024 * 1024;
const MAX_PENDING: usize = 64;

fn require(ok: bool, why: &str) -> io::Result<()> {
    if ok {
        Ok(())
    } else {
        Err(io::Error::other(why.to_owned()))
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Deserialize, serde::Serialize)]
pub enum Mode {
    #[serde(rename = "--pass")]
    Pass,
    #[serde(rename = "--omit-completion")]
    Omit,
    #[serde(rename = "--hold-other")]
    Other,
    #[serde(rename = "--hold-larg")]
    Larg,
    #[serde(rename = "--hold-provider")]
    Provider,
    #[serde(rename = "--hold-diagnostics")]
    Diagnostics,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Config {
    server: PathBuf,
    workspace: PathBuf,
    fixture: String,
    mode: Mode,
    timeout_ms: Option<u64>,
}

fn configuration() -> io::Result<(Config, PathBuf)> {
    require(
        env::args_os().skip(1).eq(["lsp", "--pair"]),
        "expected lsp --pair",
    )?;
    let exe = env::current_exe()?.canonicalize()?;
    let dir = exe
        .parent()
        .ok_or_else(|| io::Error::other("missing executable directory"))?;
    let file = dir.join("delay_proxy.json");
    let info = file.symlink_metadata()?;
    require(
        info.is_file() && info.len() <= 65536,
        "expected a regular configuration file",
    )?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        require(
            info.mode() & 0o077 == 0 && info.nlink() == 1 && dir.metadata()?.mode() & 0o077 == 0,
            "use a private directory and configuration file",
        )?;
    }
    let mut cfg: Config = serde_json::from_slice(&fs::read(file)?)?;
    require(
        cfg.fixture == "m1/a" && (1..=3_600_000).contains(&cfg.timeout_ms.unwrap_or(30_000)),
        "expected the m1/a fixture and a timeout of 1 to 3600000 milliseconds",
    )?;
    require(
        cfg.workspace.is_absolute() && cfg.server.is_absolute(),
        "paths must be absolute",
    )?;
    cfg.workspace = cfg.workspace.canonicalize()?;
    cfg.server = cfg.server.canonicalize()?;
    require(
        cfg.server.is_file()
            && cfg.server != exe
            && !cfg.server.starts_with(&cfg.workspace)
            && !dir.starts_with(&cfg.workspace),
        "select separate test and server executables outside the fixture",
    )?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let server = cfg.server.metadata()?;
        let me = exe.metadata()?;
        require(
            (server.dev(), server.ino()) != (me.dev(), me.ino()),
            "the proxy cannot launch itself",
        )?;
    }
    for (name, expected) in [(CALLER, BASE), (PROVIDER, SPEC)] {
        let path = cfg.workspace.join(name);
        let info = path.symlink_metadata()?;
        require(
            info.is_file()
                && path.canonicalize()? == path
                && info.len() == expected.len() as u64
                && fs::read(&path)? == expected.as_bytes(),
            "start with the original LF files in m1/a",
        )?;
    }
    Ok((cfg, dir.to_owned()))
}

pub struct Frame {
    wire: Vec<u8>,
    pub body: Value,
}
impl Frame {
    pub fn read(reader: &mut impl BufRead) -> io::Result<Option<Self>> {
        let mut wire = Vec::new();
        let mut length = None;
        loop {
            let at = wire.len();
            let n = reader
                .take((8192 - at) as u64)
                .read_until(b'\n', &mut wire)?;
            if at == 0 && n == 0 {
                return Ok(None);
            }
            let line = std::str::from_utf8(&wire[at..])
                .ok()
                .and_then(|s| s.strip_suffix("\r\n"))
                .ok_or_else(|| io::Error::other("invalid, truncated or oversized frame header"))?;
            if line.is_empty() {
                break;
            }
            let (key, value) = line
                .split_once(':')
                .ok_or_else(|| io::Error::other("missing header name"))?;
            if key.eq_ignore_ascii_case("Content-Length") {
                require(length.is_none(), "duplicate Content-Length")?;
                length = Some(value.trim().parse::<usize>().map_err(io::Error::other)?);
            }
        }
        let size = length.unwrap_or_default();
        require(
            (1..=MAX_FRAME).contains(&size),
            "missing or excessive payload length",
        )?;
        let start = wire.len();
        wire.resize(start + size, 0);
        reader.read_exact(&mut wire[start..])?;
        let body: Value = serde_json::from_slice(&wire[start..])?;
        require(body["jsonrpc"] == "2.0", "expected a JSON-RPC 2.0 message")?;
        Ok(Some(Self { wire, body }))
    }

    fn omit_completion(&mut self) -> io::Result<()> {
        let removed = self.body["result"]["capabilities"]
            .as_object_mut()
            .and_then(|caps| caps.remove("completionProvider"));
        require(removed.is_some(), "backend did not advertise completion")?;
        let bytes = serde_json::to_vec(&self.body)?;
        self.wire = format!("Content-Length: {}\r\n\r\n", bytes.len()).into_bytes();
        self.wire.extend(bytes);
        Ok(())
    }
}

pub struct Trace<L> {
    start: Instant,
    session: String,
    pub output: L,
}
impl<L: Write> Trace<L> {
    pub fn new(session: String, output: L) -> Self {
        Self {
            start: Instant::now(),
            session,
            output,
        }
    }
    fn record(&mut self, side: &str, body: &Value) -> io::Result<()> {
        let event = json!({
            "atMicros":self.start.elapsed().as_micros(),
            "session":self.session,"side":side,"body":body
        });
        serde_json::to_writer(&mut self.output, &event)?;
        self.output.write_all(b"\n")?;
        self.output.flush()
    }
    fn forward(&mut self, side: &str, to: &mut impl Write, frame: Frame) -> io::Result<()> {
        to.write_all(&frame.wire)?;
        to.flush()?;
        self.record(side, &frame.body)
    }
}

fn local(uri: &Value) -> Option<PathBuf> {
    let url = Url::parse(uri.as_str()?).ok()?;
    if url.query().is_some() || url.fragment().is_some() {
        return None;
    }
    url.to_file_path().ok()
}
fn selected_root<'a>(p: &'a Value, workspace: &Path) -> Option<&'a str> {
    let mut roots = vec![];
    if !p["rootUri"].is_null() {
        roots.push(&p["rootUri"]);
    }
    if !p["workspaceFolders"].is_null() {
        let folders = p["workspaceFolders"].as_array()?;
        if folders.len() > 1 {
            return None;
        }
        if let Some(first) = folders.first() {
            roots.push(&first["uri"]);
        }
    }
    if roots
        .iter()
        .any(|uri| local(uri).as_deref() != Some(workspace))
    {
        return None;
    }
    // Use the spelling the server accepted at initialization. URL parsing can
    // collapse dot segments or escaped separators that the backend refuses.
    let uri = roots.first()?.as_str()?;
    Some(uri.strip_suffix('/').unwrap_or(uri))
}
fn dot(word: &str) -> String {
    format!("{}{word}{}", &BASE[..740], &BASE[751..])
}
fn insertion(body: &Value) -> bool {
    let pos = json!({"line":25,"character":29});
    let result = &body["result"];
    let Some(items) = result.get("items").unwrap_or(result).as_array() else {
        return false;
    };
    let mut matches = items.iter().filter(|item| item["label"] == "larger");
    let Some(item) = matches.next() else {
        return false;
    };
    matches.next().is_none()
        && body.get("error").is_none()
        && item.get("insertTextFormat").is_none_or(|v| v == 1)
        && item["textEdit"] == json!({"newText":"larger","range":{"start":pos,"end":pos}})
}
fn missing_pair(list: &Value, source: &Value) -> bool {
    let Some(items) = list.as_array() else {
        return false;
    };
    items.len() == 2 && items.iter().zip([15, 25]).all(|(item, line)| {
        item.get("data").is_none_or(|data| data == source)
            && item["code"] == "spec.missingMember"
            && item["severity"] == 1
            && item["range"]
                == json!({"start":{"line":line,"character":29},"end":{"line":line,"character":35}})
    })
}

struct Buffer {
    observed: bool,
    uri: Value,
    version: i32,
    text: String,
}
impl Buffer {
    fn version(d: &Value) -> io::Result<i32> {
        d["version"]
            .as_i64()
            .and_then(|n| i32::try_from(n).ok())
            .ok_or_else(|| io::Error::other("invalid document version"))
    }
    fn update(slot: &mut Option<Self>, method: &str, p: &Value) -> io::Result<()> {
        let d = &p["textDocument"];
        match method {
            "textDocument/didOpen" => {
                let text = d["text"]
                    .as_str()
                    .ok_or_else(|| io::Error::other("missing document text"))?;
                require(
                    slot.is_none() && d["languageId"].is_string(),
                    "duplicate or invalid open",
                )?;
                *slot = Some(Self {
                    observed: false,
                    uri: d["uri"].clone(),
                    version: Self::version(d)?,
                    text: text.to_owned(),
                });
            }
            "textDocument/didChange" => {
                let doc = slot
                    .as_mut()
                    .ok_or_else(|| io::Error::other("change before open"))?;
                require(d["uri"] == doc.uri, "document URI changed during the trial")?;
                let version = Self::version(d)?;
                require(version > doc.version, "document version did not advance")?;
                let edits = &p["contentChanges"];
                let change = &edits[0];
                require(
                    edits.as_array().is_some_and(|s| s.len() == 1)
                        && change.get("range").is_none()
                        && change.get("rangeLength").is_none(),
                    "expected one full change",
                )?;
                doc.text = change["text"]
                    .as_str()
                    .ok_or_else(|| io::Error::other("missing change text"))?
                    .to_owned();
                doc.version = version;
            }
            "textDocument/didClose" => *slot = None,
            _ => {}
        }
        Ok(())
    }
}

#[derive(PartialEq, Eq)]
enum Undo {
    Waiting,
    Forwarded,
    Acknowledged,
}

enum Phase {
    New,
    Opening(Value),
    Running,
    Stopping(Value),
    Stopped,
    Exit,
}

// A candidate ID belongs to one pair of open versions. Any edit before
// receipt invalidates the candidate. A close during a hold ends the trial,
// even if an immediate reopen reuses both the text and the version.
enum Barrier {
    Looking(Vec<Value>),
    Removed,
    ExpectErrors,
    Completion(Frame),
    Reports { frames: Vec<Frame>, undo: Undo },
    Done,
}

#[derive(Clone, Copy)]
pub enum Side {
    Client,
    Server,
}
pub struct Relay<C, S, L> {
    pub client: C,
    pub server: S,
    pub trace: Trace<L>,
    phase: Phase,
    barrier: Barrier,
    root: PathBuf,
    uri_root: String,
    opens: [u64; 2],
    mode: Mode,
    caller: Option<Buffer>,
    provider: Option<Buffer>,
    deadline: Option<Instant>,
}

impl<C: Write, S: Write, L: Write> Relay<C, S, L> {
    pub fn new(
        mode: Mode,
        root: PathBuf,
        timeout: Duration,
        client: C,
        server: S,
        trace: Trace<L>,
    ) -> Self {
        let passive = matches!(mode, Mode::Pass | Mode::Omit);
        let barrier = if passive {
            Barrier::Done
        } else {
            Barrier::Looking(vec![])
        };
        Self {
            client,
            server,
            trace,
            phase: Phase::New,
            barrier,
            root,
            uri_root: String::new(),
            opens: [0; 2],
            mode,
            caller: None,
            provider: None,
            deadline: (!passive).then(|| Instant::now() + timeout),
        }
    }

    pub fn remaining(&self, now: Instant) -> io::Result<Option<Duration>> {
        let Some(end) = self.deadline else {
            return Ok(None);
        };
        require(now < end, "trial timed out before delivery")?;
        Ok(Some(end - now))
    }

    pub fn receive(&mut self, side: Side, frame: Frame) -> io::Result<()> {
        self.remaining(Instant::now())?;
        match side {
            Side::Client => {
                self.trace.record("from_client", &frame.body)?;
                self.handle_editor(frame)
            }
            Side::Server => {
                self.trace.record("from_server", &frame.body)?;
                self.handle_backend(frame)
            }
        }
    }

    fn handle_editor(&mut self, frame: Frame) -> io::Result<()> {
        let msg = &frame.body;
        let method = msg["method"].as_str().unwrap_or("");
        let mut release = false;
        match method {
            "initialize" => {
                require(
                    matches!(self.phase, Phase::New) && !msg["id"].is_null(),
                    "unexpected initialization or workspace",
                )?;
                self.uri_root = selected_root(&msg["params"], &self.root)
                    .ok_or_else(|| io::Error::other("unexpected workspace"))?
                    .to_owned();
                self.phase = Phase::Opening(msg["id"].clone());
            }
            "shutdown" => {
                require(
                    matches!(self.phase, Phase::Running)
                        && matches!(self.barrier, Barrier::Done)
                        && !msg["id"].is_null(),
                    "shutdown before the required trial completed",
                )?;
                self.phase = Phase::Stopping(msg["id"].clone());
                self.deadline = Some(Instant::now() + Duration::from_secs(10));
            }
            "exit" => {
                require(
                    matches!(self.phase, Phase::Stopped),
                    "exit before shutdown response",
                )?;
                self.phase = Phase::Exit;
            }
            _ if !matches!(self.barrier, Barrier::Done) => {
                release = self.observe(method, msg)?;
            }
            _ => {}
        }
        self.trace.forward("to_server", &mut self.server, frame)?;
        if release {
            self.release()?;
        }
        Ok(())
    }

    fn observe(&mut self, method: &str, msg: &Value) -> io::Result<bool> {
        if let Barrier::Completion(held) = &self.barrier {
            require(
                msg.get("id") != held.body.get("id"),
                "held request ID reused",
            )?;
        }
        let p = &msg["params"];
        let Some(path) = local(&p["textDocument"]["uri"]) else {
            return Ok(false);
        };
        let caller = path == self.root.join(CALLER);
        if !caller && path != self.root.join(PROVIDER) {
            return Ok(false);
        }
        let file = if caller { CALLER } else { PROVIDER };
        require(
            matches!(self.phase, Phase::Running)
                && p["textDocument"]["uri"] == format!("{}/{file}", self.uri_root),
            "pair URI does not match the initialized root",
        )?;
        if method == "textDocument/completion"
            && caller
            && self.mode != Mode::Diagnostics
            && self
                .caller
                .as_ref()
                .is_some_and(|doc| doc.text == dot("") && doc.uri == p["textDocument"]["uri"])
            && self.provider.as_ref().is_some_and(|doc| doc.text == SPEC)
            && p["position"] == json!({"line":25,"character":29})
            && let Barrier::Looking(ids) = &mut self.barrier
        {
            let id = &msg["id"];
            require(
                (id.is_string() || id.is_i64()) && ids.len() < MAX_PENDING && !ids.contains(id),
                "invalid or repeated completion ID",
            )?;
            ids.push(id.clone());
        }
        if !matches!(
            method,
            "textDocument/didOpen" | "textDocument/didChange" | "textDocument/didClose"
        ) {
            return Ok(false);
        }
        let slot = if caller {
            &mut self.caller
        } else {
            &mut self.provider
        };
        require(
            msg.get("id").is_none(),
            "document updates are notifications",
        )?;
        Buffer::update(slot, method, p)?;
        if method == "textDocument/didOpen" {
            self.opens[usize::from(!caller)] += 1;
        }
        let change = method == "textDocument/didChange";
        let a = self.caller.as_ref().map(|d| d.text.as_str());
        let b = self.provider.as_ref().map(|d| d.text.as_str());
        match &mut self.barrier {
            Barrier::Looking(ids) => {
                ids.clear();
                if self.mode == Mode::Diagnostics
                    && change
                    && !caller
                    && a == Some(BASE)
                    && b == Some(&SPEC[..150])
                {
                    require(
                        self.caller.as_ref().is_some_and(|d| d.observed)
                            && self.provider.as_ref().is_some_and(|d| d.observed),
                        "both files must be observed before Remove",
                    )?;
                    self.barrier = Barrier::Removed;
                }
            }
            Barrier::Completion(_) => {
                let provider = self.mode == Mode::Provider;
                require(
                    change && caller != provider,
                    "pair changed outside the selected edit",
                )?;
                if provider {
                    return Ok(b == Some(&SPEC[..150]) && a == Some(dot("").as_str()));
                }
                let word = if self.mode == Mode::Other {
                    "other"
                } else {
                    "larg"
                };
                return Ok(a == Some(dot(word).as_str()) && b == Some(SPEC));
            }
            Barrier::Removed | Barrier::ExpectErrors => {
                return Err(io::Error::other("expected both Remove errors before undo"));
            }
            Barrier::Reports { undo, .. } => {
                require(
                    *undo == Undo::Waiting
                        && change
                        && !caller
                        && b == Some(SPEC)
                        && a == Some(BASE),
                    "expected a provider undo with an unchanged caller",
                )?;
                *undo = Undo::Forwarded;
            }
            Barrier::Done => unreachable!(),
        }
        Ok(false)
    }

    fn handle_backend(&mut self, mut frame: Frame) -> io::Result<()> {
        let msg = &frame.body;
        if msg.get("method").is_none() {
            match &self.phase {
                Phase::Opening(id) if msg["id"] == *id => {
                    require(
                        msg["result"]["capabilities"].is_object(),
                        "initialization failed",
                    )?;
                    if self.mode == Mode::Omit {
                        frame.omit_completion()?;
                    }
                    self.phase = Phase::Running;
                }
                Phase::Stopping(id) if msg["id"] == *id => {
                    require(msg.get("result") == Some(&Value::Null), "shutdown failed")?;
                    self.phase = Phase::Stopped;
                }
                _ => {}
            }
        }
        let msg = &frame.body;
        let p = &msg["params"];
        let report = msg["method"] == "textDocument/publishDiagnostics";
        let caller_report = report && local(&p["uri"]) == Some(self.root.join(CALLER));
        let provider_report = report && local(&p["uri"]) == Some(self.root.join(PROVIDER));
        let observe = |doc: &mut Buffer| {
            let current =
                p["uri"] == doc.uri && p["version"] == doc.version && p["diagnostics"].is_array();
            doc.observed |= current;
            current
        };
        let current = caller_report && self.caller.as_mut().is_some_and(observe);
        let provider_ack = provider_report
            && self.provider.as_mut().is_some_and(observe)
            && p["diagnostics"] == json!([]);
        match &mut self.barrier {
            Barrier::Looking(ids) if msg.get("method").is_none() => {
                if let Some(i) = ids.iter().position(|id| *id == msg["id"]) {
                    ids.swap_remove(i);
                    if insertion(msg) {
                        require(
                            self.caller.as_ref().is_some_and(|d| d.observed)
                                && self.provider.as_ref().is_some_and(|d| d.observed),
                            "completion before both opened files were observed",
                        )?;
                        self.trace.record("hold", &json!({"id":msg["id"]}))?;
                        self.barrier = Barrier::Completion(frame);
                        return Ok(());
                    }
                }
            }
            Barrier::Completion(held) if msg.get("method").is_none() => {
                require(
                    msg.get("id") != held.body.get("id"),
                    "duplicate held response",
                )?;
            }
            Barrier::Removed if provider_report || caller_report => {
                require(provider_ack, "expected Remove acknowledgment first")?;
                self.barrier = Barrier::ExpectErrors;
            }
            Barrier::ExpectErrors if caller_report || provider_report => {
                let source = json!({
                    "callerOpen":self.opens[0],"providerOpen":self.opens[1],
                    "callerVersion":self.caller.as_ref().map(|d|d.version),
                    "providerVersion":self.provider.as_ref().map(|d|d.version)
                });
                require(
                    current && missing_pair(&p["diagnostics"], &source),
                    "expected exactly both errors from the acknowledged Remove",
                )?;
                self.trace
                    .record("hold", &json!({"version":p["version"]}))?;
                self.barrier = Barrier::Reports {
                    frames: vec![frame],
                    undo: Undo::Waiting,
                };
                return Ok(());
            }
            Barrier::Reports { frames, undo } => {
                // Both caller publications have the same version. The provider
                // publication is the evidence that this clear belongs to undo.
                if provider_report {
                    require(
                        provider_ack && *undo == Undo::Forwarded,
                        "unexpected provider acknowledgment",
                    )?;
                    *undo = Undo::Acknowledged;
                }
                if caller_report {
                    require(
                        *undo == Undo::Acknowledged && current && p["diagnostics"] == json!([]),
                        "early or mismatched caller clear",
                    )?;
                }
                require(
                    frames.len() < MAX_PENDING
                        && frames.iter().map(|f| f.wire.len()).sum::<usize>() + frame.wire.len()
                            <= 2 * MAX_FRAME,
                    "too many buffered messages",
                )?;
                frames.push(frame);
                if caller_report {
                    self.release()?;
                }
                return Ok(());
            }
            _ => {}
        }
        self.trace.forward("to_client", &mut self.client, frame)
    }

    fn release(&mut self) -> io::Result<()> {
        self.remaining(Instant::now())?;
        match std::mem::replace(&mut self.barrier, Barrier::Done) {
            Barrier::Completion(frame) => {
                self.trace
                    .record("release", &json!({"id":frame.body["id"]}))?;
                self.trace.forward("to_client", &mut self.client, frame)?;
            }
            Barrier::Reports {
                frames,
                undo: Undo::Acknowledged,
            } => {
                self.trace
                    .record("release", &json!({"frames":frames.len()}))?;
                for frame in frames {
                    self.trace.forward("to_client", &mut self.client, frame)?;
                }
            }
            _ => return Err(io::Error::other("no matching hold")),
        }
        self.deadline = None;
        Ok(())
    }
}

// The owner never waits for a particular direction. Blocking stdio readers
// own no relay state and cannot publish held frames.
type Message = (Side, io::Result<Option<Frame>>);
fn reader(side: Side, input: impl Read + Send + 'static, send: Sender<Message>) -> io::Result<()> {
    thread::Builder::new().spawn(move || {
        let mut reader = BufReader::new(input);
        loop {
            let frame = Frame::read(&mut reader);
            let stop = !matches!(frame, Ok(Some(_)));
            if send.send((side, frame)).is_err() || stop {
                return;
            }
        }
    })?;
    Ok(())
}

fn pump(
    cfg: Config,
    child: &mut process::Child,
    mut trace: Trace<&mut fs::File>,
) -> io::Result<()> {
    let launch = json!({
        "pid": child.id(), "proxy": process::id(), "server": cfg.server,
        "args": ["lsp","--pair"], "workspace": cfg.workspace,
        "mode": cfg.mode, "fixture": cfg.fixture
    });
    trace.record("spawn", &launch)?;
    let (tx, rx) = bounded(8);
    reader(Side::Client, io::stdin(), tx.clone())?;
    reader(Side::Server, child.stdout.take().unwrap(), tx)?;
    let timeout = Duration::from_millis(cfg.timeout_ms.unwrap_or(30_000));
    let writer = child.stdin.take().unwrap();
    let mut relay = Relay::new(
        cfg.mode,
        cfg.workspace,
        timeout,
        io::stdout().lock(),
        writer,
        trace,
    );
    loop {
        let (side, read) = match relay.remaining(Instant::now())? {
            Some(wait) => rx
                .recv_timeout(wait)
                .map_err(|_| io::Error::other("trial timed out or disconnected"))?,
            None => rx.recv().map_err(io::Error::other)?,
        };
        match (side, read?) {
            (Side::Server, None) if matches!(relay.phase, Phase::Exit) => return Ok(()),
            (Side::Client, None) if matches!(relay.phase, Phase::Exit) => continue,
            (_, None) => return Err(io::Error::other("lost session before exit")),
            (_, Some(frame)) => relay.receive(side, frame)?,
        }
    }
}

fn main() -> io::Result<()> {
    let (cfg, dir) = configuration()?;
    let ns = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(io::Error::other)?
        .as_nanos();
    let session = format!("{ns}-{}", process::id());
    let mut options = fs::OpenOptions::new();
    options.create_new(true).write(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let file = options.open(dir.join(format!("{session}.jsonl")))?;
    let mut trace = Trace::new(session, file);
    let mut child = Command::new(&cfg.server)
        .args(["lsp", "--pair"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    let outcome = pump(
        cfg,
        &mut child,
        Trace {
            start: trace.start,
            session: trace.session.clone(),
            output: &mut trace.output,
        },
    );
    if outcome.is_err() {
        let _ = child.kill();
    }
    let status = child.wait()?;
    let stop = json!({
        "pid": child.id(), "exit": status.code(),
        "completed": outcome.is_ok() && status.success()
    });
    trace.record("stop", &stop)?;
    outcome?;
    require(status.success(), "server exited unsuccessfully")
}
