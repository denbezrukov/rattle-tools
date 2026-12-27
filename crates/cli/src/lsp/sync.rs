//! Select one local pair and map only those two client URIs to host events.
use lsp_server::{Notification, Request, RequestId, Response};
use lsp_types::{
    DidChangeTextDocumentParams, DidCloseTextDocumentParams, DidOpenTextDocumentParams,
    InitializeParams, TextDocumentContentChangeEvent,
};
use rattle_tools_host::{Event, PairFile, PairRoot, Session};
use serde::Deserialize;
use serde_json::Value;
use std::path::PathBuf;
use url::Url;

const ROOT_REQUIRED: &str = "Select one local file workspace for the Rattle pair.";
const INVALID_ROOT: &str =
    "Use an absolute local file URI without dot segments, queries or fragments.";

// Zed 1.33 and Preview 1.34 queue the existing buffers in one foreground
// update. The workspaceFolders handler runs there too, so a response to a
// request sent after the first open follows the batch on the stdio stream.
// LSP alone makes no such guarantee. Never use a timer to infer a closed peer.
enum Replay {
    FirstOpen,
    AwaitingFolders,
    Unconfirmed,
    Ready,
}

// At most one server request per stdio session, in its own ID namespace.
fn replay_id() -> RequestId {
    "rattle-tools/zed-replay".to_owned().into()
}

pub(super) struct Workspace {
    root: PathBuf,
    replay: Replay,
    pub session: Session,
    pub data_support: bool,
    caller_uri: Option<String>,
    provider_uri: Option<String>,
}

// Serde can decode a Rust struct from a positional array. That would turn
// e.g. a six-element list into ClientCapabilities and claim the session.
// Compare the structure of recognized fields with their wire representation
// once at startup. Unknown extension fields and arbitrary options stay legal.
pub(super) fn same_containers(given: &Value, wire: &Value) -> bool {
    match (given, wire) {
        (Value::Object(a), Value::Object(b)) => b
            .iter()
            .all(|(key, value)| a.get(key).is_none_or(|item| same_containers(item, value))),
        (Value::Array(a), Value::Array(b)) => {
            a.len() == b.len()
                && a.iter()
                    .zip(b)
                    .all(|(item, value)| same_containers(item, value))
        }
        (Value::Object(_) | Value::Array(_), _) | (_, Value::Object(_) | Value::Array(_)) => false,
        _ => true,
    }
}

impl Workspace {
    pub fn open(params: Value) -> Result<Self, &'static str> {
        let uri = |value: &Value| value.as_str().and_then(local_path).ok_or(INVALID_ROOT);
        let root = match params.get("rootUri") {
            Some(v) if !v.is_null() => Some(uri(v)?),
            _ => None,
        };
        let folder = match params.get("workspaceFolders") {
            None | Some(Value::Null) => None,
            Some(Value::Array(list)) => match list.as_slice() {
                [] => None,
                [one] => Some(uri(&one["uri"])?),
                _ => return Err(ROOT_REQUIRED),
            },
            _ => return Err(ROOT_REQUIRED),
        };
        if let (Some(a), Some(b)) = (&root, &folder)
            && a != b
        {
            return Err("The workspace folder and root URI must select the same directory.");
        }
        let root = folder.or(root).ok_or(ROOT_REQUIRED)?;
        let wire = InitializeParams::deserialize(&params)
            .and_then(serde_json::to_value)
            .map_err(|_| "Invalid initialize parameters.")?;
        if !same_containers(&params, &wire) {
            return Err("Use named fields for initialization objects.");
        }
        let pair =
            PairRoot::open(&root).map_err(|_| "Cannot open the selected local pair directory.")?;
        Ok(Self {
            root,
            session: Session::new(pair),
            replay: if matches!(
                params.pointer("/clientInfo/name").and_then(Value::as_str),
                Some("Zed" | "Zed Preview")
            ) && params.pointer("/capabilities/workspace/workspaceFolders")
                == Some(&Value::Bool(true))
            {
                Replay::FirstOpen
            } else {
                Replay::Ready
            },
            data_support: params
                .pointer("/capabilities/textDocument/publishDiagnostics/dataSupport")
                == Some(&Value::Bool(true)),
            caller_uri: None,
            provider_uri: None,
        })
    }

    pub fn replaying(&self) -> bool {
        !matches!(self.replay, Replay::Ready)
    }

    pub fn replay_request(&mut self) -> Option<Request> {
        if matches!(self.replay, Replay::FirstOpen)
            && (self.caller_uri.is_some() || self.provider_uri.is_some())
        {
            self.replay = Replay::AwaitingFolders;
            return Some(Request::new(
                replay_id(),
                "workspace/workspaceFolders".into(),
                (),
            ));
        }
        None
    }

    pub fn confirm_replay(&mut self, response: Response) -> Result<(), &'static str> {
        if !matches!(self.replay, Replay::AwaitingFolders) || response.id != replay_id() {
            return Ok(());
        }
        // Consume this response even if it cannot confirm the workspace.
        self.replay = Replay::Unconfirmed;
        // Only compare with the already selected root. A response never
        // selects a new workspace or grants additional filesystem access.
        if let Ok(Value::Array(folders)) = response.response_result
            && let [folder] = folders.as_slice()
            && folder["name"].is_string()
            && folder["uri"].as_str().and_then(local_path).as_ref() == Some(&self.root)
        {
            // A closed peer may have changed on disk since initialization.
            // Refresh it before the first warning or diagnostic is prepared.
            self.session.apply(Event::Refresh).map_err(
                |_| "Could not refresh the pair. Open both files or restart the language server.",
            )?;
            self.replay = Replay::Ready;
            Ok(())
        } else {
            Err(
                "Could not confirm the Zed workspace. Open both pair files or restart the language server.",
            )
        }
    }

    pub fn file(&self, uri: &str) -> Option<PairFile> {
        if uri.ends_with('/') {
            return None;
        }
        let path = local_path(uri)?;
        [PairFile::Caller, PairFile::Provider]
            .into_iter()
            .find(|f| self.root.join(f.path()) == path)
    }

    // A client can spell the same local path in several ways. Keep exactly
    // the spelling it opened until the corresponding close is accepted.
    pub fn uri(&self, file: PairFile) -> String {
        let open = match file {
            PairFile::Caller => &self.caller_uri,
            PairFile::Provider => &self.provider_uri,
        };
        open.clone().unwrap_or_else(|| {
            Url::from_file_path(self.root.join(file.path()))
                .expect("workspace roots are absolute local paths")
                .into()
        })
    }

    /// On a successful close, return the URI whose diagnostics must be cleared.
    pub fn update(&mut self, n: Notification) -> Option<String> {
        if n.method == "workspace/didChangeWatchedFiles" {
            let changes = n.params["changes"].as_array()?;
            if changes.iter().any(|e| {
                matches!(e["type"].as_u64(), Some(1..=3))
                    && e["uri"].as_str().and_then(|u| self.file(u)).is_some()
            }) {
                let _ = self.session.apply(Event::Refresh);
            }
            return None;
        }
        let uri = n.params.pointer("/textDocument/uri")?.as_str()?;
        let file = self.file(uri)?;
        let slot = match file {
            PairFile::Caller => &mut self.caller_uri,
            PairFile::Provider => &mut self.provider_uri,
        };
        if n.method != "textDocument/didOpen" && slot.as_deref() != Some(uri) {
            return None;
        }
        let opening = (n.method == "textDocument/didOpen").then(|| uri.to_owned());
        let event = match n.method.as_str() {
            "textDocument/didOpen" => {
                let Ok(p) = serde_json::from_value::<DidOpenTextDocumentParams>(n.params) else {
                    return None;
                };
                let doc = p.text_document;
                Event::Open {
                    file,
                    version: doc.version,
                    text: doc.text.into(),
                }
            }
            "textDocument/didChange" => {
                // The untagged full-change type also accepts unknown keys.
                // Reject the whole array if even one edit carries a range.
                if n.params["contentChanges"].as_array().is_none_or(|edits| {
                    edits.iter().any(|e| {
                        !e.is_object() || e.get("range").is_some() || e.get("rangeLength").is_some()
                    })
                }) {
                    return None;
                }
                let Ok(mut p) = serde_json::from_value::<DidChangeTextDocumentParams>(n.params)
                else {
                    return None;
                };
                let Some(TextDocumentContentChangeEvent::TextDocumentContentChangeWholeDocument(
                    last,
                )) = p.content_changes.pop()
                else {
                    return None;
                };
                Event::Change {
                    file,
                    version: p.text_document.version,
                    text: last.text.into(),
                }
            }
            "textDocument/didClose" => {
                if serde_json::from_value::<DidCloseTextDocumentParams>(n.params).is_err() {
                    return None;
                }
                Event::Close(file)
            }
            _ => return None,
        };
        // A notification has no reply. A rejected event preserves its prior state.
        self.session.apply(event).ok()?;
        if n.method == "textDocument/didClose" {
            return slot.take();
        }
        if opening.is_some() {
            *slot = opening;
            if self.caller_uri.is_some() && self.provider_uri.is_some() {
                self.replay = Replay::Ready;
            }
        }
        None
    }
}

// URL parsers can remove escaped dot segments, tabs and newlines before the
// client path is checked. Validate the original spelling, then decode once.
fn local_path(uri: &str) -> Option<PathBuf> {
    let (scheme, rest) = uri.split_once(':')?;
    if !scheme.eq_ignore_ascii_case("file")
        || !rest.starts_with('/')
        || rest.contains(['?', '#', '\\'])
        || rest.chars().any(|c| c.is_control() || c == ' ')
    {
        return None;
    }
    let path = if let Some(network) = rest.strip_prefix("//") {
        let (authority, path) = network.split_once('/')?;
        if !authority.is_empty() && !authority.eq_ignore_ascii_case("localhost") {
            return None;
        }
        path
    } else {
        rest.strip_prefix('/')?
    };
    for escape in path.split('%').skip(1) {
        let byte = escape.get(..2)?;
        if !byte.bytes().all(|c| c.is_ascii_hexdigit())
            || matches!(u8::from_str_radix(byte, 16).ok()?, 0 | b'/' | b'\\')
        {
            return None;
        }
    }
    for segment in path.strip_suffix('/').unwrap_or(path).split('/') {
        if (segment.is_empty() && !path.is_empty())
            || matches!(
                segment.replace("%2e", ".").replace("%2E", ".").as_str(),
                "." | ".."
            )
        {
            return None;
        }
    }
    Url::parse(uri).ok()?.to_file_path().ok()
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use serde_json::json;
    use std::path::Path;

    #[test]
    fn full_text_only_and_ordered() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/m1/a")
            .canonicalize()
            .unwrap();
        let uri = Url::from_file_path(path.join("specs/Lib.antt")).unwrap();
        let mut ws = Workspace::open(
            json!({"capabilities":{},"rootUri":Url::from_file_path(&path).unwrap()}),
        )
        .unwrap();
        let saved = ws.session.snapshot();
        ws.update(Notification::new(
            "textDocument/didOpen".into(),
            json!({
                "textDocument":{"uri":uri,"languageId":"antt","version":0,"text":"unsaved"}
            }),
        ));
        let opened = ws.session.snapshot();
        assert_eq!(opened.version(PairFile::Provider), Some(0));
        assert_eq!(opened.input().provider().text(), Ok("unsaved"));
        let change = |version: i32, changes: Value| {
            Notification::new(
                "textDocument/didChange".into(),
                json!({"textDocument":{"uri":uri,"version":version},"contentChanges":changes}),
            )
        };
        for changes in [
            json!([]),
            json!([{"text":"first"},{"text":0}]),
            json!([{"range":{},"text":"x"},{"text":"last"}]),
            json!([{"text":"one"},{"rangeLength":2,"text":"two"}]),
            json!([{"range":null,"text":"x"}]),
            json!([["invalid"]]),
        ] {
            ws.update(change(1, changes.clone()));
            assert_eq!(ws.session.snapshot(), opened, "{changes}");
        }
        ws.update(change(1, json!([{"text":"first"},{"text":"last"}])));
        let latest = ws.session.snapshot();
        assert_eq!(latest.input().provider().text(), Ok("last"));
        ws.update(change(1, json!([{"text":"stale"}])));
        assert_eq!(ws.session.snapshot(), latest);
        ws.update(Notification::new(
            "textDocument/didClose".into(),
            json!({"textDocument":{"uri":uri}}),
        ));
        assert_eq!(ws.session.snapshot().input(), saved.input());
    }
}
