//! Exercise the complete workflow on the wire, in memory and on disk.
#![cfg(unix)]
mod support;

use rattle_tools_host::{
    self as host, Analysis, FileInput, FilePosition, Limits, Lookup,
    PairFile::{Caller, Provider},
    PairInput, PassStatus, Severity, TargetId, Unavailable,
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{fs, process::Command};
use support::*;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Step<'a> {
    name: &'a str,
    versions: (i32, Option<i32>),
    // Caller byte offset followed by the independently reviewed LSP position.
    sites: [[u32; 3]; 2],
    definitions: [Option<[u32; 2]>; 2],
    completion: Option<(&'a str, u32, u32)>,
    errors: Vec<(&'a str, &'a str, u32, u32)>,
    complete: bool,
    exit: i32,
}

fn inputs(name: &str) -> (String, Option<String>) {
    let (mut a, mut b) = (BASE.to_owned(), SPEC.to_owned());
    match name {
        "Dot" => a.replace_range(740..751, ""),
        "Remove" | "RemoveAgain" => b.truncate(150),
        "MoveProvider" => b.insert_str(150, "-- note\n"),
        "MoveCaller" => a.insert_str(630, "let _spare: u64 = 0; "),
        "Break" => {
            a.replace_range(634..643, "");
            assert_eq!(&a[634..635], ",");
            assert_eq!(&a[676..679], "max");
        }
        "Rename" => {
            a = a.replace("larger", "greater");
            b = b.replace("larger", "greater");
        }
        "Unavailable" => return (a, None),
        "Base" | "Restore" | "Close" | "Reopen" | "Undo" => {}
        _ => panic!("unrecognized mutation {name}"),
    }
    (a, Some(b))
}

fn position(s: &str, byte: u32) -> Value {
    let prefix = &s[..byte as usize];
    let last = prefix.rsplit('\n').next().unwrap();
    json!({"line":prefix.matches('\n').count(),"character":last.encode_utf16().count()})
}
fn range(s: &str, start: u32, end: u32) -> Value {
    json!({"start":position(s,start),"end":position(s,end)})
}
fn path(id: host::FileId) -> &'static str {
    if id == Caller.id() {
        CALLER
    } else {
        assert_eq!(id, Provider.id());
        PROVIDER
    }
}

fn analyze(step: &Step<'_>, a: &str, b: Option<&str>) -> Analysis {
    let partner = match b {
        Some(text) => FileInput::available(Provider.id(), text),
        None => FileInput::unavailable(Provider.id(), Unavailable::Missing),
    };
    let pair = PairInput::new(TargetId(1), FileInput::available(Caller.id(), a), partner).unwrap();
    let result = host::analyze(&pair, Limits::default());
    let errors: Vec<_> = result
        .diagnostics()
        .iter()
        .map(|d| {
            let item = &d.diagnostic;
            assert_eq!(item.severity, Severity::Error);
            (path(d.file), item.code, item.span.start(), item.span.end())
        })
        .collect();
    assert_eq!(errors, step.errors, "{} findings", step.name);
    assert_eq!(
        result.coverage().is_complete(),
        step.complete,
        "{}",
        step.name
    );
    result
}

fn pass_name(pass: host::Pass) -> &'static str {
    use host::Pass::*;
    match pass {
        Input => "input",
        Syntax => "syntax",
        Bodies => "bodies",
        Exports => "exports",
        References => "references",
    }
}

fn check_disk(pair: &Pair, step: &Step<'_>, analysis: &Analysis) {
    let out = Command::new(BINARY)
        .args(["check", "--pair", "--workspace"])
        .arg(&pair.0)
        .arg("--json")
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(step.exit), "{} {out:?}", step.name);
    assert!(out.stderr.is_empty());
    let r: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(r["schemaVersion"], 1);
    assert_eq!(r["scope"], "pair");
    assert_eq!(r["offsetEncoding"], "utf-8-bytes");
    let missing = usize::from(analysis.input().provider().text().is_err());
    assert_eq!(
        r["inputs"],
        json!({"discovered":2,"eligible":2,"excluded":0,
        "examined":2-missing,"blocked":missing})
    );
    let passes = analysis
        .coverage()
        .passes()
        .iter()
        .map(|p| {
            let status = match p.status {
                PassStatus::Complete => "complete",
                PassStatus::InvalidSource => "invalidSource",
                PassStatus::Unavailable(Unavailable::Missing) => "unavailable",
                other => panic!("unexpected coverage {other:?}"),
            };
            let mut item = json!({
                "path":path(p.file), "pass":pass_name(p.pass), "status":status
            });
            if status == "unavailable" {
                item["reason"] = json!("missing");
            }
            item
        })
        .collect::<Vec<_>>();
    assert_eq!(
        r["coverage"],
        json!({"complete":step.complete,"passes":passes})
    );
    let issues = analysis
        .diagnostics()
        .iter()
        .map(|issue| {
            let d = &issue.diagnostic;
            json!({"path":path(issue.file),"code":d.code,"start":d.span.start(),"end":d.span.end(),
            "message":d.message,"origin":pass_name(issue.origin),
            "severity":"error","relatedTargets":[],"edits":[]})
        })
        .collect::<Vec<_>>();
    assert_eq!(r["diagnostics"], json!(issues));
}

fn report(c: &Client, pair: &Pair, file: &str, version: Option<i32>, items: Vec<Value>) {
    let mut params = json!({"uri":pair.uri(file),"diagnostics":items});
    if let Some(v) = version {
        params["version"] = json!(v);
    }
    assert_eq!(
        c.recv(),
        json!({"jsonrpc":"2.0","method":"textDocument/publishDiagnostics","params":params})
    );
}

fn queries(c: &mut Client, pair: &Pair, step: &Step<'_>, analysis: &Analysis) {
    let input = analysis.input();
    let a = input.caller().text().unwrap();
    let params = |pos| json!({"textDocument":{"uri":pair.uri(CALLER)},"position":position(a,pos)});
    let at = |byte| FilePosition {
        target: input.target(),
        file: Caller.id(),
        byte,
    };
    for (i, [byte, line, col]) in step.sites.into_iter().enumerate() {
        assert_eq!(position(a, byte), json!({"line":line,"character":col}));
        let actual = match analysis.definition(at(byte)).value {
            Lookup::Exact(place) => {
                assert_eq!(place.file, Provider.id());
                Some([place.span.start(), place.span.end()])
            }
            Lookup::Absent | Lookup::Unknown | Lookup::NoSite => None,
            Lookup::Ambiguous => panic!("unexpected ambiguity"),
        };
        assert_eq!(actual, step.definitions[i], "{} byte {byte}", step.name);
        let target = actual.map(|[x, y]| {
            json!({"uri":pair.uri(PROVIDER),
            "range":range(input.provider().text().unwrap(),x,y)})
        });
        let r = c.request(byte, "textDocument/definition", params(byte));
        assert_eq!(r.get("result"), Some(&json!(target)), "{} {r}", step.name);
    }
    let byte = step.sites[1][0];
    let ideas = analysis.complete(at(byte)).value;
    let edits = ideas
        .iter()
        .map(|item| {
            (
                item.name.as_str(),
                item.replacement.start(),
                item.replacement.end(),
            )
        })
        .collect::<Vec<_>>();
    assert_eq!(
        edits,
        step.completion.into_iter().collect::<Vec<_>>(),
        "{}",
        step.name
    );
    let r = c.request("completion", "textDocument/completion", params(byte));
    let items = edits
        .iter()
        .map(|&(name, x, y)| {
            json!({"label":name,"insertTextFormat":1,
        "textEdit":{"newText":name,"range":range(a,x,y)}})
        })
        .collect::<Vec<_>>();
    assert_eq!(r["result"], json!({"isIncomplete":true,"items":items}));
    if let Some((_, x, y)) = step.completion {
        let mut accepted = a.to_owned();
        accepted.replace_range(
            x as usize..y as usize,
            r["result"]["items"][0]["textEdit"]["newText"]
                .as_str()
                .unwrap(),
        );
        if step.name == "Dot" {
            assert_eq!(accepted, format!("{}{}", &BASE[..746], &BASE[751..]));
        } else {
            assert_eq!(accepted, a);
        }
    }
    assert!(c.notices.is_empty(), "unclaimed traffic {:?}", c.notices);
}

fn replay(rows: &[Step<'_>], base: &Step<'_>) {
    let pair = Pair::new();
    let unavailable = rows[0].name == "Unavailable";
    if unavailable {
        fs::remove_file(pair.0.join(PROVIDER)).unwrap();
    }
    let mut c = Client::spawn();
    c.start(&pair);
    if unavailable {
        let warning = c.recv();
        assert_eq!(warning["method"], "window/showMessage");
        assert_eq!(warning["params"]["type"], 2);
        assert!(
            warning["params"]["message"]
                .as_str()
                .unwrap()
                .contains(PROVIDER)
        );
    }
    for (i, step) in rows.iter().enumerate() {
        let (a, b) = inputs(step.name);
        let (caller, provider) = step.versions;
        let fresh = analyze(step, &a, b.as_deref());
        if i == 0 {
            if let Some(text) = &b {
                c.open(&pair, PROVIDER, text, 1);
                report(&c, &pair, PROVIDER, Some(1), vec![]);
            }
            c.open(&pair, CALLER, &a, 1);
        } else {
            match step.name {
                "Dot" | "Restore" => c.change(&pair, CALLER, &a, caller),
                "Remove" | "RemoveAgain" | "Undo" => {
                    c.change(&pair, PROVIDER, b.as_ref().unwrap(), provider.unwrap())
                }
                "Close" => {
                    c.close(&pair, PROVIDER);
                    report(&c, &pair, PROVIDER, None, vec![]);
                }
                "Reopen" => c.open(&pair, PROVIDER, SPEC, 1),
                _ => unreachable!(),
            }
        }
        if provider.is_some() {
            report(&c, &pair, PROVIDER, provider, vec![]);
        }
        let errors = fresh
            .diagnostics()
            .iter()
            .filter(|d| d.file == Caller.id())
            .map(|issue| {
                let d = &issue.diagnostic;
                json!({"source":"rattle-tools","code":d.code,"severity":1,"message":d.message,
                "range":range(&a,d.span.start(),d.span.end())})
            })
            .collect();
        report(&c, &pair, CALLER, Some(caller), errors);
        queries(&mut c, &pair, step, &fresh);
        if step.name == "Remove" {
            check_disk(&pair, base, &analyze(base, BASE, Some(SPEC)));
        }
        let copy = Pair::new();
        fs::write(copy.0.join(CALLER), &a).unwrap();
        if let Some(text) = b {
            fs::write(copy.0.join(PROVIDER), text).unwrap();
        } else {
            fs::remove_file(copy.0.join(PROVIDER)).unwrap();
        }
        check_disk(&copy, step, &fresh);
    }
    assert!(c.finish().is_empty());
    assert_eq!(fs::read(pair.0.join(CALLER)).unwrap(), BASE.as_bytes());
    if !unavailable {
        assert_eq!(fs::read(pair.0.join(PROVIDER)).unwrap(), SPEC.as_bytes());
    }
}

#[test]
fn pair_transcript() {
    assert_eq!((BASE.len(), SPEC.len()), (1323, 222));
    let csv = include_str!("../../../docs/research/navigation.csv");
    for i in [376, 740] {
        assert!(csv.lines().any(|row|row==format!(
            "definition,programs/separate/a/{CALLER},{i},{},larger,programs/separate/a/{PROVIDER},161,167,larger",i+6)));
    }
    let tape = fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/m1/session.jsonl"
    ))
    .expect("missing pair transcript");
    let steps = tape
        .lines()
        .map(|line| serde_json::from_str::<Step>(line).unwrap())
        .collect::<Vec<_>>();
    let cases = steps.iter().map(|s| s.name).collect::<Vec<_>>();
    assert_eq!(
        cases,
        [
            "Base",
            "Dot",
            "Restore",
            "Remove",
            "Undo",
            "RemoveAgain",
            "Close",
            "Reopen",
            "MoveProvider",
            "MoveCaller",
            "Break",
            "Rename",
            "Unavailable"
        ]
    );
    replay(&steps[..8], &steps[0]);
    for row in &steps[8..] {
        replay(std::slice::from_ref(row), &steps[0]);
    }
}

// The executable and these tests share the framed relay. Process management is
// used only by the standalone example.
#[path = "../examples/delay_proxy.rs"]
#[allow(dead_code)]
mod delay_proxy;
use delay_proxy::{
    Frame, Mode, Relay,
    Side::{self, Client as ToServer, Server as ToClient},
    Trace,
};
use std::io;
use std::time::{Duration, Instant};

type Memory = Relay<Vec<u8>, Vec<u8>, Vec<u8>>;

fn wire(body: &Value) -> Vec<u8> {
    let s = serde_json::to_string_pretty(body).unwrap();
    format!(
        "Content-Type: application/vscode-jsonrpc; charset=utf-8\r\nContent-Length: {}\r\n\r\n{s}",
        s.len()
    )
    .into_bytes()
}
fn send(r: &mut Memory, side: Side, mut body: Value) -> io::Result<()> {
    body["jsonrpc"] = json!("2.0");
    let bytes = wire(&body);
    r.receive(side, Frame::read(&mut bytes.as_slice())?.unwrap())
}
fn handshake(pair: &Pair, mode: Mode) -> Memory {
    let mut r = Relay::new(
        mode,
        pair.0.clone(),
        Duration::from_secs(30),
        vec![],
        vec![],
        Trace::new("memory".into(), vec![]),
    );
    send(
        &mut r,
        ToServer,
        json!({"method":"initialize","params":{"rootUri":pair.uri(""),"capabilities":{}},"id":1}),
    )
    .unwrap();
    let setup = json!({
        "jsonrpc":"2.0", "id":1, "result":{"capabilities":{
            "definitionProvider":true,
            "completionProvider":{"triggerCharacters":["."]}
        }}
    });
    send(&mut r, ToClient, setup.clone()).unwrap();
    if mode != Mode::Omit {
        assert_eq!(r.client, wire(&setup));
    }
    r
}

#[test]
fn capability_control() {
    let pair = Pair::new();
    for mode in [Mode::Pass, Mode::Omit] {
        let mut r = handshake(&pair, mode);
        let mut bytes = r.client.as_slice();
        let body = Frame::read(&mut bytes).unwrap().unwrap().body;
        assert!(bytes.is_empty());
        let mut caps = json!({"definitionProvider":true});
        if mode == Mode::Pass {
            caps["completionProvider"] = json!({"triggerCharacters":["."]});
        }
        assert_eq!(
            body,
            json!({"jsonrpc":"2.0","id":1,"result":{"capabilities":caps}})
        );
        let extra =
            json!({"jsonrpc":"2.0","id":"1","result":{"capabilities":{"completionProvider":{}}}});
        send(&mut r, ToClient, extra.clone()).unwrap();
        assert!(r.client.ends_with(&wire(&extra)));
    }
    let mut missing = handshake(&pair, Mode::Other);
    assert!(send(&mut missing, ToServer, json!({"method":"shutdown","id":2})).is_err());
}

fn open_buffers(pair: &Pair, mode: Mode, a: &str) -> Memory {
    let mut r = handshake(pair, mode);
    send(
        &mut r,
        ToServer,
        json!({"method":"initialized","params":{}}),
    )
    .unwrap();
    for (name, text, language) in [(CALLER, a, "rattle"), (PROVIDER, SPEC, "antt")] {
        send(
            &mut r,
            ToServer,
            json!({"method":"textDocument/didOpen","params":{"textDocument":{
            "uri":pair.uri(name),"languageId":language,"text":text,"version":1}}}),
        )
        .unwrap();
    }
    r.client.clear();
    r.server.clear();
    r
}
fn publication(pair: &Pair, path: &str, version: i32, items: Vec<Value>) -> Value {
    json!({"jsonrpc":"2.0","method":"textDocument/publishDiagnostics",
        "params":{"uri":pair.uri(path),"version":version,"diagnostics":items}})
}
fn launch(pair: &Pair, mode: Mode, a: &str) -> Memory {
    let mut r = open_buffers(pair, mode, a);
    for path in [PROVIDER, CALLER] {
        send(&mut r, ToClient, publication(pair, path, 1, vec![])).unwrap();
    }
    r.client.clear();
    r
}
fn change(pair: &Pair, path: &str, v: i32, text: &str) -> Value {
    json!({"jsonrpc":"2.0","method":"textDocument/didChange","params":{
        "textDocument":{"uri":pair.uri(path),"version":v},"contentChanges":[{"text":text}]}})
}
fn dot(word: &str) -> String {
    format!("{}{word}{}", &BASE[..740], &BASE[751..])
}
fn suggest(r: &mut Memory, pair: &Pair, id: &Value) -> Value {
    send(
        r,
        ToServer,
        json!({"id":id,"method":"textDocument/completion","params":{
        "textDocument":{"uri":pair.uri(CALLER)},"position":{"line":25,"character":29}}}),
    )
    .unwrap();
    json!({
        "jsonrpc":"2.0", "id":id, "result":{"isIncomplete":true, "items":[{
            "label":"larger", "insertTextFormat":1,
            "textEdit":{"newText":"larger", "range":range(BASE,740,740)}
        }]}
    })
}
fn hold(r: &mut Memory, pair: &Pair, id: &Value) -> Value {
    let reply = suggest(r, pair, id);
    send(r, ToClient, reply.clone()).unwrap();
    assert!(r.client.is_empty(), "no completed response was held");
    reply
}

#[test]
fn release_after_full_change() {
    let pair = Pair::new();
    for (mode, word, id) in [
        (Mode::Other, "other", json!(42)),
        (Mode::Other, "other", json!("42")),
        (Mode::Larg, "larg", json!(0)),
    ] {
        let mut r = launch(&pair, mode, &dot(""));
        let reply = hold(&mut r, &pair, &id);
        let mut expected = vec![];
        if id.is_number() {
            send(&mut r, ToServer, change(&pair, CALLER, 2, &dot(&word[..1]))).unwrap();
            assert!(r.client.is_empty(), "released at first letter");
            send(
                &mut r,
                ToServer,
                json!({"id":"42","method":"textDocument/definition","params":{
                "textDocument":{"uri":pair.uri(CALLER)},"position":{"line":15,"character":29}}}),
            )
            .unwrap();
            let other = json!({"jsonrpc":"2.0","id":"42","result":null});
            send(&mut r, ToClient, other.clone()).unwrap();
            expected = wire(&other);
            let cancel = json!({"jsonrpc":"2.0","method":"$/cancelRequest","params":{"id":id}});
            send(&mut r, ToServer, cancel.clone()).unwrap();
            // Check both directions before providing a second letter.
            assert_eq!(r.client, expected);
            assert!(r.server.ends_with(&wire(&cancel)));
            send(&mut r, ToServer, change(&pair, CALLER, 3, &dot(&word[..2]))).unwrap();
            assert_eq!(r.client, expected);
        }
        let final_change = change(&pair, CALLER, 6, &dot(word));
        send(&mut r, ToServer, final_change.clone()).unwrap();
        assert!(r.server.ends_with(&wire(&final_change)));
        expected.extend(wire(&reply));
        assert_eq!(r.client, expected);
        let events = String::from_utf8(r.trace.output).unwrap();
        let log = events
            .lines()
            .map(|s| serde_json::from_str::<Value>(s).unwrap())
            .collect::<Vec<_>>();
        let tail = &log[log.len() - 3..];
        assert_eq!(tail[0]["side"], "to_server");
        assert_eq!(tail[0]["body"], final_change);
        assert_eq!(tail[1]["side"], "release");
        assert_eq!(tail[1]["body"]["id"], id);
        assert_eq!(tail[2]["side"], "to_client");
        assert_eq!(tail[2]["body"], reply);
    }
}

#[test]
fn require_acknowledged_pair() {
    let pair = Pair::new();
    for suffix in [
        "specs/n/../Lib.antt",
        "specs/%2e/Lib.antt",
        "specs/Lib.antt/",
        "specs//Lib.antt",
        "specs%2FLib.antt",
    ] {
        let mut r = handshake(&pair, Mode::Provider);
        let uri = pair.uri(PROVIDER).replace(PROVIDER, suffix);
        let open = json!({"method":"textDocument/didOpen","params":{"textDocument":{
            "uri":uri,"languageId":"antt","text":SPEC,"version":1}}});
        assert!(send(&mut r, ToServer, open).is_err(), "accepted {suffix}");
    }
    let mut r = open_buffers(&pair, Mode::Provider, &dot(""));
    let reply = suggest(&mut r, &pair, &json!(9));
    assert!(
        send(&mut r, ToClient, reply).is_err(),
        "neither opening acknowledged"
    );
}

#[test]
fn provider_only_change() {
    let pair = Pair::new();
    let mut r = launch(&pair, Mode::Provider, &dot(""));
    let reply = hold(&mut r, &pair, &json!("expected"));
    let remove = change(&pair, PROVIDER, 8, &SPEC[..150]);
    send(&mut r, ToServer, remove.clone()).unwrap();
    assert!(r.server.ends_with(&wire(&remove)));
    assert_eq!(r.client, wire(&reply));
    let mut alias = remove.clone();
    alias["params"]["textDocument"]["uri"] = json!(
        pair.uri(PROVIDER)
            .replace("specs/Lib.antt", "specs/changed/../Lib.antt")
    );
    for bad in [
        alias,
        change(&pair, CALLER, 2, &dot("larg")),
        change(&pair, PROVIDER, 1, &SPEC[..150]),
        json!({"method":"textDocument/didClose","params":{"textDocument":{"uri":pair.uri(PROVIDER)}}}),
    ] {
        let mut r = launch(&pair, Mode::Provider, &dot(""));
        hold(&mut r, &pair, &json!(9));
        assert!(send(&mut r, ToServer, bad).is_err());
        assert!(r.client.is_empty());
    }
}

#[test]
fn ordered_diagnostic_delivery() {
    let p = Pair::new();
    let remove = || {
        let mut r = launch(&p, Mode::Diagnostics, BASE);
        send(&mut r, ToServer, change(&p, PROVIDER, 2, &SPEC[..150])).unwrap();
        r
    };
    let report = |uri: &str, version, items| publication(&p, uri, version, items);
    let start = || {
        let mut r = remove();
        send(&mut r, ToClient, report(PROVIDER, 2, vec![])).unwrap();
        r.client.clear();
        r
    };
    let errors = report(
        CALLER,
        1,
        [376, 740]
            .into_iter()
            .map(|x| {
                json!({
                    "code":"spec.missingMember", "severity":1,
                    "range":range(BASE,x,x+6), "message":"missing"
                })
            })
            .collect(),
    );
    let clear = report(CALLER, 1, vec![]);
    let undone = report(PROVIDER, 3, vec![]);
    let undo = change(&p, PROVIDER, 3, SPEC);
    let mut r = start();
    send(&mut r, ToClient, errors.clone()).unwrap();
    assert!(r.client.is_empty());
    send(&mut r, ToServer, undo.clone()).unwrap();
    assert!(r.server.ends_with(&wire(&undo)));
    send(&mut r, ToClient, undone.clone()).unwrap();
    assert!(r.client.is_empty());
    send(&mut r, ToClient, clear.clone()).unwrap();
    assert_eq!(
        r.client,
        [wire(&errors), wire(&undone), wire(&clear)].concat()
    );

    let mut waiting = remove();
    assert!(
        send(&mut waiting, ToClient, errors.clone()).is_err(),
        "credited before Remove acknowledgment"
    );
    let mut stale = remove();
    assert!(send(&mut stale, ToClient, report(PROVIDER, 1, vec![])).is_err());
    let mut premature = start();
    assert!(send(&mut premature, ToClient, clear.clone()).is_err());
    let mut old_source = start();
    let mut bad = errors.clone();
    bad["params"]["diagnostics"][0]["data"] = json!({
        "callerOpen":1,"callerVersion":1,"providerOpen":1,"providerVersion":1
    });
    assert!(send(&mut old_source, ToClient, bad).is_err());
    let mut no_ack = start();
    send(&mut no_ack, ToClient, errors.clone()).unwrap();
    send(&mut no_ack, ToServer, undo.clone()).unwrap();
    assert!(send(&mut no_ack, ToClient, clear.clone()).is_err());
    assert!(no_ack.client.is_empty());

    let mut early = start();
    send(&mut early, ToClient, errors.clone()).unwrap();
    assert!(send(&mut early, ToClient, clear).is_err());
    assert!(early.client.is_empty());
    let mut absent = start();
    assert!(send(&mut absent, ToServer, undo).is_err());
    assert!(absent.client.is_empty());
    let mut late = start();
    send(&mut late, ToClient, errors).unwrap();
    assert!(
        late.remaining(Instant::now() + Duration::from_secs(31))
            .is_err()
    );
    assert!(late.client.is_empty());
}
