//! Build diagnostics off-thread. Only the session owner can send the batch.
use super::{queries::range, sync::Workspace};
use lsp_server::{Message, Notification};
use rattle_tools_host::{
    self as host, LineIndex,
    PairFile::{self, Caller, Provider},
    Snapshot, Unavailable,
};
use serde_json::{Value, json};
use std::io::{self, Write};

pub(super) struct Batch {
    unavailable: Option<Unavailable>,
    reports: Vec<Notification>,
}

fn diagnostics(params: Value) -> Notification {
    Notification {
        method: "textDocument/publishDiagnostics".into(),
        params,
    }
}

pub(super) fn clear(out: &mut impl Write, uri: String) -> io::Result<()> {
    Message::Notification(diagnostics(json!({"uri":uri,"diagnostics":[]}))).write(out)
}

impl Batch {
    pub fn prepare(ws: &Workspace) -> impl FnOnce(&Snapshot, &host::Cancellation) -> Self + use<> {
        let data_support = ws.data_support;
        // A provider publication also acknowledges the version used for
        // the next caller report, even when both lists are empty.
        let files = [(Provider, ws.uri(Provider)), (Caller, ws.uri(Caller))];
        move |snapshot, _| {
            let input = snapshot.input();
            let unavailable = input.provider().text().err();
            let mut reports = Vec::new();
            if files.iter().all(|(f, _)| snapshot.version(*f).is_none()) {
                return Self {
                    unavailable,
                    reports,
                };
            }
            let analysis = host::analyze(input, host::Limits::default());
            let data = data_support.then(|| {
                json!({
                    "callerOpen":snapshot.open_generation(Caller),
                    "providerOpen":snapshot.open_generation(Provider),
                    "callerVersion":snapshot.version(Caller),
                    "providerVersion":snapshot.version(Provider)
                })
            });
            for (file, uri) in files {
                let Some(version) = snapshot.version(file) else {
                    continue;
                };
                let items = items_for(&analysis, file, data.as_ref());
                reports.push(diagnostics(
                    json!({"uri":uri,"version":version,"diagnostics":items}),
                ));
            }
            Self {
                unavailable,
                reports,
            }
        }
    }

    pub fn send(self, out: &mut impl Write, warned: &mut bool) -> io::Result<()> {
        if let Some(reason) = self.unavailable
            && !*warned
        {
            let message = format!(
                "{} is unavailable. {}. Restore this file to enable contract navigation.",
                Provider.path(),
                reason.message()
            );
            Message::Notification(Notification::new(
                "window/showMessage".into(),
                json!({"type":2,"message":message}),
            ))
            .write(out)?;
        }
        *warned = self.unavailable.is_some();
        for report in self.reports {
            Message::Notification(report).write(out)?;
        }
        Ok(())
    }
}

fn items_for(analysis: &host::Analysis, file: PairFile, data: Option<&Value>) -> Vec<Value> {
    let source = match file {
        Caller => analysis.input().caller(),
        Provider => analysis.input().provider(),
    };
    let Ok(text) = source.text() else {
        return Vec::new();
    };
    let index = LineIndex::new(text).expect("pair inputs fit in 32 bits");
    analysis
        .diagnostics()
        .iter()
        .filter(|d| d.file == file.id())
        .filter_map(|entry| {
            let d = &entry.diagnostic;
            let range = range(&index, d.span)?;
            let mut item = json!({
                "range": range,
                "severity": 1,
                "code": d.code,
                "source": "rattle-tools",
                "message": d.message
            });
            if let Some(data) = data {
                item["data"] = data.clone();
            }
            Some(item)
        })
        .collect()
}
