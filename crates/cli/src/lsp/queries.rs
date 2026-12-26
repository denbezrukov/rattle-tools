//! Convert coordinates and run a read-only query on one immutable pair.
use super::sync::{Workspace, same_containers};
use lsp_server::{ErrorCode, Request, Response};
use lsp_types::{CompletionParams, DefinitionParams, Position, Range};
use rattle_tools_host::{self as host, FilePosition, LineIndex, Lookup, PairFile, Snapshot, Span};
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Clone, Copy)]
pub(super) enum Kind {
    Definition,
    Completion,
}

impl Kind {
    pub fn from_method(method: &str) -> Option<Self> {
        match method {
            "textDocument/definition" => Some(Self::Definition),
            "textDocument/completion" => Some(Self::Completion),
            _ => None,
        }
    }

    pub fn parse(self, ws: &Workspace, request: &Request) -> Result<Option<Query>, &'static str> {
        let p = &request.params;
        // Parse the original URI before URL normalization. Recognized fields
        // such as Position and CompletionContext must be named objects.
        let raw = p
            .pointer("/textDocument/uri")
            .and_then(Value::as_str)
            .ok_or("Expected a text document URI.")?;
        let (position, wire) = match self {
            Self::Definition => {
                let params = DefinitionParams::deserialize(p)
                    .map_err(|_| "Invalid definition parameters.")?;
                (
                    params.text_document_position_params.position,
                    serde_json::to_value(params),
                )
            }
            Self::Completion => {
                let params = CompletionParams::deserialize(p)
                    .map_err(|_| "Invalid completion parameters.")?;
                (
                    params.text_document_position_params.position,
                    serde_json::to_value(params),
                )
            }
        };
        if !same_containers(p, &wire.map_err(|_| "Invalid query parameters.")?) {
            return Err("Use named fields for query objects.");
        }
        // LSP's uinteger ends at 2^31 - 1. Only clamp a column after
        // checking that it is representable on the wire.
        if position.line > i32::MAX as u32 || position.character > i32::MAX as u32 {
            return Err("Position exceeds the LSP unsigned integer range.");
        }
        if ws.file(raw) != Some(PairFile::Caller) {
            return Ok(None);
        }
        Ok(Some(Query {
            kind: self,
            position,
            provider: ws.uri(PairFile::Provider),
        }))
    }
}

pub(super) struct Query {
    kind: Kind,
    position: Position,
    provider: String,
}

pub(super) fn range(index: &LineIndex<'_>, span: Span) -> Option<Range> {
    let point = |byte| {
        let p = index.position(byte).ok()?;
        Some(Position::new(p.line, p.character))
    };
    Some(Range::new(point(span.start())?, point(span.end())?))
}

impl Query {
    pub fn answer(self, snapshot: &Snapshot, id: lsp_server::RequestId) -> Response {
        let input = snapshot.input();
        let Ok(src) = input.caller().text() else {
            return Response::new_ok(id, Value::Null);
        };
        let index = LineIndex::new(src).expect("pair inputs fit in 32 bits");
        let p = host::Position {
            line: self.position.line,
            character: self.position.character,
        };
        let Ok(byte) = index.offset(p) else {
            return Response::new_err(
                id,
                ErrorCode::InvalidParams as i32,
                "Invalid UTF-16 position.".into(),
            );
        };
        let at = FilePosition {
            target: input.target(),
            file: input.caller().id(),
            byte,
        };
        let analysis = host::analyze(input, host::Limits::default());
        let result = match self.kind {
            Kind::Definition => {
                let target = match analysis.definition(at).value {
                    Lookup::Exact(loc) if loc.file == input.provider().id() => input
                        .provider()
                        .text()
                        .ok()
                        .and_then(|src| LineIndex::new(src).ok())
                        .and_then(|lines| range(&lines, loc.span)),
                    _ => None,
                };
                target.map_or(
                    Value::Null,
                    |range| json!({"uri":self.provider,"range":range}),
                )
            }
            Kind::Completion => {
                let items: Vec<_> = analysis
                    .complete(at)
                    .value
                    .into_iter()
                    .filter_map(|s| {
                        let range = range(&index, s.replacement)?;
                        Some(json!({
                            "label": s.name,
                            "insertTextFormat": 1,
                            "textEdit": {"newText": s.name, "range": range}
                        }))
                    })
                    .collect();
                // A prefix edit changes the replacement range even if the
                // same name is still the best match.
                json!({"isIncomplete":true,"items":items})
            }
        };
        Response::new_ok(id, result)
    }
}
