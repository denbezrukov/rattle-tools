//! Independent, framed JSON client for the compiled binary.

use serde_json::{Value, json};
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::{Duration, Instant};
use url::Url;

pub const BINARY: &str = env!("CARGO_BIN_EXE_rattle-tools");
pub const CALLER: &str = "src/lib.rt";
pub const PROVIDER: &str = "specs/Lib.antt";
pub const BASE: &str = include_str!("../../../../fixtures/m1/a/src/lib.rt");
pub const SPEC: &str = include_str!("../../../../fixtures/m1/a/specs/Lib.antt");
const TIMEOUT: Duration = Duration::from_secs(10);

pub struct Pair(pub PathBuf);

impl Pair {
    pub fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("stdio 🦀 #{}-{id}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        for (path, text) in [(CALLER, BASE), (PROVIDER, SPEC)] {
            let path = dir.join(path);
            fs::create_dir(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        }
        Self(dir)
    }

    pub fn uri(&self, file: &str) -> String {
        Url::from_file_path(self.0.join(file)).unwrap().to_string()
    }
}

impl Drop for Pair {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

pub struct Client {
    child: Child,
    messages: Receiver<Value>,
    reader: Option<thread::JoinHandle<()>>,
    pub notices: Vec<Value>,
}

impl Client {
    pub fn spawn() -> Self {
        let mut child = Command::new(BINARY)
            .args(["lsp", "--pair"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut reader = BufReader::new(child.stdout.take().unwrap());
        let (sender, messages) = mpsc::channel();
        let reader = thread::spawn(move || {
            loop {
                let mut header = String::new();
                if reader.read_line(&mut header).unwrap() == 0 {
                    break;
                }
                let length: usize = header
                    .strip_prefix("Content-Length: ")
                    .unwrap()
                    .strip_suffix("\r\n")
                    .unwrap()
                    .parse()
                    .unwrap();
                assert!((1..=64 * 1024 * 1024).contains(&length));
                header.clear();
                reader.read_line(&mut header).unwrap();
                assert_eq!(header, "\r\n");
                let mut bytes = vec![0; length];
                reader.read_exact(&mut bytes).unwrap();
                let msg: Value = serde_json::from_slice(&bytes).unwrap();
                assert_eq!(msg["jsonrpc"], "2.0");
                if sender.send(msg).is_err() {
                    break;
                }
            }
        });
        Self {
            child,
            messages,
            reader: Some(reader),
            notices: Vec::new(),
        }
    }

    pub fn frame(&mut self, data: &[u8], step: usize) {
        let mut bytes = format!("Content-Length: {}\r\n\r\n", data.len()).into_bytes();
        bytes.extend_from_slice(data);
        self.write(&bytes, step);
    }

    pub fn write(&mut self, bytes: &[u8], step: usize) {
        let writer = self.child.stdin.as_mut().unwrap();
        for chunk in bytes.chunks(step) {
            writer.write_all(chunk).unwrap();
        }
    }

    pub fn send(&mut self, msg: Value) {
        self.frame(&serde_json::to_vec(&msg).unwrap(), usize::MAX);
    }

    pub fn recv(&self) -> Value {
        self.messages
            .recv_timeout(TIMEOUT)
            .expect("expected a complete LSP message")
    }

    pub fn response(&mut self, id: Value) -> Value {
        for _ in 0..128 {
            let msg = self.recv();
            if let Some(actual) = msg.get("id") {
                assert_eq!(*actual, id, "unexpected or duplicate reply");
                assert_ne!(msg.get("error").is_some(), msg.get("result").is_some());
                return msg;
            }
            assert!(msg["method"].is_string());
            self.notices.push(msg);
        }
        panic!("no response to {id}");
    }

    pub fn request(&mut self, id: impl Into<Value>, method: &str, params: Value) -> Value {
        let id = id.into();
        self.send(json!({"jsonrpc":"2.0","id":id,"method":method,"params":params}));
        self.response(id)
    }

    pub fn notify(&mut self, method: &str, params: Value) {
        self.send(json!({"jsonrpc":"2.0","method":method,"params":params}));
    }

    pub fn start(&mut self, pair: &Pair) -> Value {
        let params = json!({"processId":null,"capabilities":{},"rootUri":pair.uri("")});
        let init = self.request("init", "initialize", params);
        assert!(init["result"].is_object(), "{init}");
        self.notify("initialized", json!({}));
        init["result"].clone()
    }

    pub fn open(&mut self, pair: &Pair, path: &str, text: &str, version: i32) {
        let language = if path.ends_with(".rt") {
            "rattle"
        } else {
            "antt"
        };
        self.notify(
            "textDocument/didOpen",
            json!({"textDocument":{
            "uri":pair.uri(path),"languageId":language,"version":version,"text":text}}),
        );
    }

    pub fn change(&mut self, pair: &Pair, path: &str, text: &str, version: i32) {
        self.notify(
            "textDocument/didChange",
            json!({"textDocument":{"uri":pair.uri(path),"version":version},
            "contentChanges":[{"text":text}]}),
        );
    }

    pub fn close(&mut self, pair: &Pair, path: &str) {
        self.notify(
            "textDocument/didClose",
            json!({"textDocument":{"uri":pair.uri(path)}}),
        );
    }

    /// Return all notifications that arrived while waiting for responses.
    pub fn finish(mut self) -> Vec<Value> {
        let reply = self.request("bye", "shutdown", Value::Null);
        assert_eq!(reply.get("result"), Some(&Value::Null));
        self.notify("exit", Value::Null);
        // Keep stdin open. The process must honor exit without waiting for EOF.
        let deadline = Instant::now() + TIMEOUT;
        while self.child.try_wait().unwrap().is_none() {
            assert!(Instant::now() < deadline, "server ignored exit");
            thread::yield_now();
        }
        assert!(self.child.wait().unwrap().success());
        assert_eq!(
            self.messages.recv_timeout(TIMEOUT),
            Err(mpsc::RecvTimeoutError::Disconnected)
        );
        self.reader.take().unwrap().join().unwrap();
        std::mem::take(&mut self.notices)
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
