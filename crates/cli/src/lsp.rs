//! One ordered stdio session per explicitly selected pair.
mod diagnostics;
mod queries;
mod sync;
mod transport;

#[cfg(all(test, unix))]
mod tests;

use crossbeam_channel::{Sender, bounded, select};
use diagnostics::Batch;
use lsp_server::{ErrorCode, Message, Notification, Request, RequestId, Response};
use lsp_types::{
    CompletionOptions, InitializeResult, PositionEncodingKind, ServerCapabilities, ServerInfo,
    TextDocumentSyncKind,
};
use queries::Kind;
use rattle_tools_host::{Cancellation, Completed, Event, PublishError};
use serde_json::Value;
use std::collections::HashMap;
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
    let (workers, jobs) = bounded::<Job>(FOREGROUND + BACKGROUND);
    thread::Builder::new()
        .name("lsp-worker".into())
        .spawn(move || {
            for job in jobs {
                job()
            }
        })?;
    serve(transport, workers)
}

const FOREGROUND: usize = 6;
const BACKGROUND: usize = 2;

enum Finished {
    Reply(RequestId, Completed<Response>),
    Report(Completed<Batch>),
}

struct Dispatch {
    workers: Sender<Job>,
    results: Sender<Finished>,
    pending: HashMap<RequestId, Cancellation>,
    // Count jobs until they return, including jobs whose requests have
    // already received a cancellation. A reused ID can name a different job.
    queries: usize,
    reports: usize,
    warned: bool,
}

fn serve<W: Write>(transport: Transport<W>, workers: Sender<Job>) -> io::Result<u8> {
    let Transport { input, mut output } = transport;
    let (results, finished) = bounded(FOREGROUND + BACKGROUND);
    let mut dispatch = Dispatch {
        workers,
        results,
        pending: HashMap::new(),
        queries: 0,
        reports: 0,
        warned: false,
    };
    let mut state = State::New;
    loop {
        let incoming = select! {
            recv(input) -> event => {
                let Ok(event) = event else { return Ok(1) };
                Some(event?)
            }
            recv(finished) -> result => {
                if let State::Connected { workspace, .. } = &mut state {
                    let result = result.expect("owner retains results sender");
                    dispatch.send(workspace, result, &mut output)?;
                }
                None
            }
        };
        match incoming {
            Some(Incoming::Invalid(code)) => transport::reject(&mut output, code)?,
            Some(Incoming::Request(request)) => {
                dispatch.request(&mut state, request, &mut output)?
            }
            Some(Incoming::Response(response)) => {
                if let State::Connected {
                    workspace,
                    ready: true,
                } = &mut state
                    && let Err(message) = workspace.confirm_replay(response)
                {
                    Message::Notification(Notification::new(
                        "window/showMessage".into(),
                        serde_json::json!({"type":2,"message":message}),
                    ))
                    .write(&mut output)?;
                }
            }
            Some(Incoming::Notification(n)) => {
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
                        dispatch.notify(workspace, n, &mut output)?;
                    }
                }
            }
            None => {}
        }
        if let State::Connected {
            workspace,
            ready: true,
        } = &mut state
        {
            if let Some(request) = workspace.replay_request() {
                Message::Request(request).write(&mut output)?;
            }
            if workspace.replaying() {
                continue;
            }
            diagnostics::check_provider(workspace, &mut dispatch.warned, &mut output)?;
            dispatch.background(workspace)?;
        }
    }
}

fn reply(out: &mut impl Write, response: Response) -> io::Result<()> {
    Message::Response(response).write(out)
}

fn cancelled(out: &mut impl Write, id: RequestId) -> io::Result<()> {
    reply(
        out,
        Response::new_err(
            id,
            ErrorCode::RequestCanceled as i32,
            "Request cancelled.".into(),
        ),
    )
}

impl Dispatch {
    fn request(
        &mut self,
        state: &mut State,
        request: Request,
        out: &mut impl Write,
    ) -> io::Result<()> {
        if self.pending.contains_key(&request.id) {
            // Reject the invalid envelope without completing the original ID.
            return transport::reject(out, ErrorCode::InvalidRequest);
        }
        if let State::Connected {
            workspace,
            ready: true,
        } = state
            && let Some(kind) = Kind::from_method(&request.method)
        {
            return self.query(workspace, kind, request, out);
        }
        let response = state.request(request, &self.workers)?;
        if matches!(state, State::Shutdown) {
            for (id, token) in self.pending.drain() {
                token.cancel();
                cancelled(out, id)?;
            }
        }
        reply(out, response)
    }

    fn notify(
        &mut self,
        ws: &mut Workspace,
        n: Notification,
        out: &mut impl Write,
    ) -> io::Result<()> {
        if n.method == "$/cancelRequest" {
            if let Some(raw) = n.params.get("id")
                && let Ok(id) = serde_json::from_value::<RequestId>(raw.clone())
                && let Some(token) = self.pending.remove(&id)
            {
                token.cancel();
                cancelled(out, id)?;
            }
        } else if let Some(uri) = ws.update(n) {
            diagnostics::clear(out, uri)?;
        }
        Ok(())
    }

    // Both queues have space for every admitted job. A busy worker must
    // never make the owner wait for room to send another job.
    fn submit(&self, task: impl FnOnce() -> Finished + Send + 'static) -> io::Result<()> {
        let results = self.results.clone();
        self.workers
            .try_send(Box::new(move || {
                let _ = results.send(task());
            }))
            .map_err(|_| io::Error::other("LSP worker unavailable"))
    }

    fn query(
        &mut self,
        ws: &mut Workspace,
        kind: Kind,
        request: Request,
        out: &mut impl Write,
    ) -> io::Result<()> {
        let error = |code: ErrorCode, reason: &str| {
            Response::new_err(request.id.clone(), code as i32, reason.into())
        };
        let query = match kind.parse(ws, &request) {
            Err(e) => return reply(out, error(ErrorCode::InvalidParams, e)),
            Ok(None) => return reply(out, Response::new_ok(request.id, Value::Null)),
            Ok(Some(q)) => q,
        };
        if ws.replaying() {
            return reply(
                out,
                error(
                    ErrorCode::RequestFailed,
                    "Waiting for Zed to restore open files. Retry when ready.",
                ),
            );
        }
        if self.queries >= FOREGROUND {
            return reply(
                out,
                error(
                    ErrorCode::RequestFailed,
                    "The query queue is full. Retry the request.",
                ),
            );
        }
        if ws.session.apply(Event::Refresh).is_err() {
            return reply(
                out,
                error(ErrorCode::RequestFailed, "Could not refresh the pair."),
            );
        }
        let work = ws.session.work();
        let id = request.id;
        self.pending.insert(id.clone(), work.cancellation());
        self.queries += 1;
        self.submit(move || {
            Finished::Reply(
                id.clone(),
                work.run(|snapshot, _| query.answer(snapshot, id)),
            )
        })
    }

    fn background(&mut self, ws: &mut Workspace) -> io::Result<()> {
        if self.reports < BACKGROUND
            && let Some(work) = ws.session.take_background()
        {
            let prepare = Batch::prepare(ws);
            self.reports += 1;
            self.submit(move || Finished::Report(work.run(prepare)))?;
        }
        Ok(())
    }

    fn send(
        &mut self,
        ws: &mut Workspace,
        result: Finished,
        out: &mut impl Write,
    ) -> io::Result<()> {
        match result {
            Finished::Reply(id, completed) => {
                self.queries -= 1;
                match ws
                    .session
                    .publish(completed, |response| reply(out, response))
                {
                    // Cancellation was acknowledged immediately. Never remove
                    // a newer job that has since reused this ID.
                    Err(PublishError::Cancelled) => return Ok(()),
                    Err(PublishError::ContentModified) => reply(
                        out,
                        Response::new_err(
                            id.clone(),
                            ErrorCode::ContentModified as i32,
                            "The pair changed during the request.".into(),
                        ),
                    )?,
                    Ok(sent) => sent?,
                }
                self.pending.remove(&id);
            }
            Finished::Report(completed) => {
                self.reports -= 1;
                if let Ok(sent) = ws.session.publish(completed, |batch| batch.send(out)) {
                    sent?;
                }
            }
        }
        Ok(())
    }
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
        definition_provider: Some(true.into()),
        completion_provider: Some(CompletionOptions {
            trigger_characters: Some(vec![".".into()]),
            ..CompletionOptions::default()
        }),
        text_document_sync: Some(TextDocumentSyncKind::Full.into()),
        ..ServerCapabilities::default()
    };
    let server = ServerInfo::new(
        "rattle-tools".into(),
        Some(env!("CARGO_PKG_VERSION").into()),
    );
    InitializeResult::new(capabilities, Some(server))
}
