//! Drive the real owner. Taking a job acknowledges the snapshot it captured.
//! Nothing here relies on the OS running one thread faster than another.
use super::*;
use crossbeam_channel::Receiver;
use serde_json::json;
use std::{path::Path, time::Duration};
use url::Url;

const TIMEOUT: Duration = Duration::from_secs(8);
const SPEC: &str = include_str!("../../../../fixtures/m1/a/specs/Lib.antt");
const BASE: &str = include_str!("../../../../fixtures/m1/a/src/lib.rt");

struct Capture(Sender<Value>, Vec<u8>);
impl Write for Capture {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.1.extend_from_slice(buf);
        Ok(buf.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        let text = std::str::from_utf8(&self.1).unwrap();
        let (header, bytes) = text.split_once("\r\n\r\n").unwrap();
        assert_eq!(header, format!("Content-Length: {}", bytes.len()));
        let msg: Value = serde_json::from_str(bytes).unwrap();
        assert_eq!(msg["jsonrpc"], "2.0");
        self.0.send_timeout(msg, TIMEOUT).unwrap();
        self.1.clear();
        Ok(())
    }
}

struct Trial {
    send: Sender<io::Result<Incoming>>,
    jobs: Receiver<Job>,
    sent: Receiver<Value>,
    owner: thread::JoinHandle<u8>,
    caller: String,
    provider: String,
}

impl Trial {
    fn start() -> Self {
        let (send, input) = bounded(8);
        let (workers, jobs) = bounded(8);
        let (tx, sent) = bounded(64);
        let output = Capture(tx, vec![]);
        let owner = thread::spawn(move || serve(Transport { input, output }, workers).unwrap());
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/m1/a")
            .canonicalize()
            .unwrap();
        let uri = |rel: &str| Url::from_file_path(root.join(rel)).unwrap().to_string();
        let c = Self {
            send,
            jobs,
            sent,
            owner,
            caller: uri("src/lib.rt"),
            provider: uri("specs/Lib.antt"),
        };
        c.request(
            0,
            "initialize",
            json!({"rootUri":uri(""),"capabilities":{}}),
        );
        c.job()();
        c.answer(json!(0));
        c.notify("initialized", json!({}));
        c.job()();
        c.notify(
            "textDocument/didOpen",
            json!({"textDocument":{
            "uri":c.caller,"version":1,"languageId":"rattle","text":BASE}}),
        );
        c.job()();
        c.clear(&c.caller, Some(1));
        c.open_provider(SPEC)();
        c.empty_reports(1);
        c
    }
    fn request(&self, id: impl Into<RequestId>, method: &str, params: Value) {
        let req = Request {
            id: id.into(),
            method: method.into(),
            params,
        };
        self.send
            .send_timeout(Ok(Incoming::Request(req)), TIMEOUT)
            .unwrap();
    }
    fn notify(&self, method: &str, params: Value) {
        let notice = Notification {
            method: method.into(),
            params,
        };
        self.send
            .send_timeout(Ok(Incoming::Notification(notice)), TIMEOUT)
            .unwrap();
    }
    fn job(&self) -> Job {
        self.jobs.recv_timeout(TIMEOUT).unwrap()
    }
    fn recv(&self) -> Value {
        self.sent.recv_timeout(TIMEOUT).unwrap()
    }
    fn answer(&self, id: Value) -> Value {
        let msg = self.recv();
        assert_eq!(msg["id"], id, "{msg}");
        assert!(msg.get("error").is_none());
        msg.get("result").expect("missing result").clone()
    }
    fn error(&self, id: Value, code: i32) {
        let msg = self.recv();
        assert_eq!(msg["id"], id, "{msg}");
        assert_eq!(msg["error"]["code"], code, "{msg}");
        assert!(msg.get("result").is_none());
    }
    fn jump(&self, id: i32) {
        assert_eq!(
            self.answer(json!(id)),
            json!({"uri":self.provider,
            "range":{"start":{"line":7,"character":11},"end":{"line":7,"character":17}}})
        );
    }
    fn clear(&self, uri: &str, version: Option<i32>) {
        let msg = self.recv();
        assert_eq!(msg["method"], "textDocument/publishDiagnostics", "{msg}");
        let mut p = json!({"uri":uri,"diagnostics":[]});
        if let Some(v) = version {
            p["version"] = json!(v);
        }
        assert_eq!(msg["params"], p);
    }
    fn empty_reports(&self, v: i32) {
        self.clear(&self.provider, Some(v));
        self.clear(&self.caller, Some(1));
    }
    fn open_provider(&self, text: &str) -> Job {
        self.notify(
            "textDocument/didOpen",
            json!({"textDocument":{
            "uri":self.provider,"version":1,"languageId":"antt","text":text}}),
        );
        self.job()
    }
    fn close_provider(&self) {
        self.notify(
            "textDocument/didClose",
            json!({"textDocument":{"uri":self.provider}}),
        );
        self.clear(&self.provider, None);
        self.job()();
        self.clear(&self.caller, Some(1));
    }
    fn change(&self, v: i32, text: &str) -> Job {
        self.notify(
            "textDocument/didChange",
            json!({"textDocument":{"uri":self.provider,"version":v},
            "contentChanges":[{"text":text}]}),
        );
        self.job()
    }
    fn query(&self, id: impl Into<RequestId>, method: &str) -> Job {
        self.request(
            id,
            method,
            json!({"textDocument":{"uri":self.caller},
            "position":{"line":15,"character":29}}),
        );
        self.job()
    }
    fn finish(self) {
        self.notify("exit", Value::Null);
        assert!(matches!(
            self.sent.recv_timeout(TIMEOUT),
            Err(crossbeam_channel::RecvTimeoutError::Disconnected)
        ));
        assert_eq!(self.owner.join().unwrap(), 0);
        assert!(self.jobs.is_empty());
    }
}

const DEFINITION: &str = "textDocument/definition";
#[test]
fn out_of_order_replies() {
    let c = Trial::start();
    let removed = c.change(2, &SPEC[..150]);
    let old = c.query("7".to_string(), DEFINITION);
    let canceled = c.query(7, "textDocument/completion");
    c.notify("$/cancelRequest", json!({"id":7}));
    c.error(json!(7), -32800);
    c.change(3, SPEC)();
    c.empty_reports(3);

    // Reuse the integer ID before its canceled worker returns. The string ID
    // must independently receive ContentModified. No Remove errors may escape.
    let reused = c.query(7, DEFINITION);
    removed();
    canceled();
    old();
    c.error(json!("7"), -32801);
    reused();
    c.jump(7);

    // Even identical versions and text cannot carry a response across opens.
    c.close_provider();
    for text in [&SPEC[..150], SPEC] {
        let prior = c.open_provider(text);
        let pending = c.query(8, DEFINITION);
        c.close_provider();
        c.open_provider(SPEC)();
        c.empty_reports(1);
        prior();
        pending();
        c.error(json!(8), -32801);
        c.query(9, DEFINITION)();
        c.jump(9);
        c.close_provider();
    }

    let mut held = Vec::new();
    for id in 10..16 {
        held.push(c.query(id, DEFINITION));
    }
    let overflow = |id: i32| {
        c.request(
            id,
            DEFINITION,
            json!({"textDocument":{"uri":c.caller},"position":{"line":15,"character":29}}),
        );
        c.error(json!(id), -32803);
    };
    overflow(16);
    c.notify("$/cancelRequest", json!({"id":10}));
    c.error(json!(10), -32800);
    overflow(17); // The canceled worker still occupies a slot.
    c.request(18, "shutdown", Value::Null);
    let mut stopped = Vec::new();
    for _ in 11..16 {
        let r = c.recv();
        assert_eq!(r["error"]["code"], -32800);
        stopped.push(r["id"].as_i64().unwrap());
    }
    stopped.sort_unstable();
    assert_eq!(stopped, [11, 12, 13, 14, 15]);
    assert!(c.answer(json!(18)).is_null());
    for job in held.into_iter().rev() {
        job();
    }
    c.finish();
}

#[test]
fn provider_recovers_while_reports_are_held() {
    let c = Trial::start();
    let unavailable = " ".repeat(rattle_tools_host::MAX_INPUT_BYTES + 1);
    let first = c.change(2, &unavailable);
    assert_eq!(c.recv()["method"], "window/showMessage");
    let recovery = c.change(3, SPEC);
    // Both report slots are occupied. A second outage is still observable.
    c.notify(
        "textDocument/didChange",
        json!({"textDocument":{"uri":c.provider,"version":4},
        "contentChanges":[{"text":unavailable}]}),
    );
    assert_eq!(c.recv()["method"], "window/showMessage");
    first();
    recovery();
    c.job()();
    c.empty_reports(4);
    c.change(5, SPEC)();
    c.empty_reports(5);
    c.query(9, DEFINITION)();
    c.jump(9);
    c.request(10, "shutdown", Value::Null);
    assert!(c.answer(json!(10)).is_null());
    c.finish();
}
