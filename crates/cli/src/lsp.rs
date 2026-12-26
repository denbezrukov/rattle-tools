//! One ordered stdio session per explicitly selected pair.
mod sync;
mod transport;

use crossbeam_channel::{Sender, bounded};
use lsp_server::{ErrorCode, Message, Request, Response};
use lsp_types::{
    InitializeResult, PositionEncodingKind, ServerCapabilities, ServerInfo, TextDocumentSyncKind,
};
use serde_json::Value;
use std::io::{self, Write};
use std::thread;
use sync::Workspace;
use transport::{Incoming, Transport};

type Job = Box<dyn FnOnce() + Send>;

enum State {
    New,
    Connected {
        workspace: Box<Workspace>,
        ready: bool,
    },
    Shutdown,
}

pub(crate) fn run() -> io::Result<u8> {
    let transport = transport::stdio()?;
    let (workers, jobs) = bounded::<Job>(8);
    thread::Builder::new()
        .name("lsp-worker".into())
        .spawn(move || {
            for job in jobs {
                job()
            }
        })?;
    serve(transport, workers)
}

fn serve<W: Write>(transport: Transport<W>, workers: Sender<Job>) -> io::Result<u8> {
    let Transport { input, mut output } = transport;
    let mut state = State::New;
    for event in input {
        match event? {
            Incoming::Invalid(code) => transport::reject(&mut output, code)?,
            Incoming::Request(request) => {
                let reply = state.request(request, &workers)?;
                Message::Response(reply).write(&mut output)?;
            }
            Incoming::Notification(n) => {
                if n.method == "exit" && no_params(&n.params) {
                    return Ok(if matches!(state, State::Shutdown) {
                        0
                    } else {
                        1
                    });
                }
                if let State::Connected { workspace, ready } = &mut state {
                    if n.method == "initialized" && n.params.is_object() {
                        *ready = true;
                    } else if *ready {
                        workspace.update(n);
                    }
                }
            }
        }
    }
    Ok(1)
}

impl State {
    fn request(&mut self, request: Request, workers: &Sender<Job>) -> io::Result<Response> {
        let Request { id, method, params } = request;
        let error =
            |code: ErrorCode, why: &str| Response::new_err(id.clone(), code as i32, why.into());
        let reply = match (&*self, method.as_str()) {
            (Self::Shutdown, _) => error(ErrorCode::InvalidRequest, "The session has shut down."),
            (Self::New, "initialize") => {
                // Opening the selected root and reading saved sources is the
                // only blocking job during initialization. No document work
                // can precede this answer.
                let (send, recv) = bounded(1);
                workers
                    .send(Box::new(move || {
                        let _ = send.send(Workspace::open(params));
                    }))
                    .map_err(|_| io::Error::other("LSP worker stopped"))?;
                match recv
                    .recv()
                    .map_err(|_| io::Error::other("Initialization worker stopped"))?
                {
                    Ok(workspace) => {
                        *self = Self::Connected {
                            workspace: Box::new(workspace),
                            ready: false,
                        };
                        Response::new_ok(id, capabilities())
                    }
                    Err(reason) => error(ErrorCode::InvalidParams, reason),
                }
            }
            (_, "initialize") => error(ErrorCode::InvalidRequest, "Already initialized."),
            (Self::New | Self::Connected { ready: false, .. }, _) => error(
                ErrorCode::ServerNotInitialized,
                "Complete initialization first.",
            ),
            (_, "shutdown") => {
                if no_params(&params) {
                    *self = Self::Shutdown;
                    Response::new_ok(id, Value::Null)
                } else {
                    error(ErrorCode::InvalidParams, "Shutdown takes no parameters.")
                }
            }
            _ => error(ErrorCode::MethodNotFound, "Unknown method."),
        };
        Ok(reply)
    }
}

fn no_params(params: &Value) -> bool {
    params.is_null() || params.as_object().is_some_and(|obj| obj.is_empty())
}

fn capabilities() -> InitializeResult {
    let capabilities = ServerCapabilities {
        position_encoding: Some(PositionEncodingKind::UTF16),
        text_document_sync: Some(TextDocumentSyncKind::Full.into()),
        ..ServerCapabilities::default()
    };
    let server = ServerInfo::new(
        "rattle-tools".into(),
        Some(env!("CARGO_PKG_VERSION").into()),
    );
    InitializeResult::new(capabilities, Some(server))
}
