//! Exercise the real child process without using the server's protocol types.
#![cfg(unix)]
mod support;

use serde_json::{Value, json};
use std::fs;
use support::*;

fn span(line: u32, start: u32, end: u32) -> Value {
    json!({"start":{"line":line,"character":start},"end":{"line":line,"character":end}})
}

fn at(pair: &Pair, line: u32, character: u32) -> Value {
    json!({"textDocument":{"uri":pair.uri(CALLER)},"position":{"line":line,"character":character}})
}

fn target(pair: &Pair, line: u32) -> Value {
    json!({"uri":pair.uri(PROVIDER),"range":span(line,11,17)})
}

fn jump(c: &mut Client, pair: &Pair, line: u32) -> Value {
    let response = c.request("definition", "textDocument/definition", at(pair, line, 29));
    response
        .get("result")
        .expect("expected a definition result")
        .clone()
}

fn next_notice(c: &mut Client, method: &str) -> Value {
    let msg = if c.notices.is_empty() {
        c.recv()
    } else {
        c.notices.remove(0)
    };
    assert_eq!(msg["method"], method, "{msg}");
    msg["params"].clone()
}

fn diagnostics(c: &mut Client, pair: &Pair, file: &str, version: Option<i32>) -> Vec<Value> {
    let d = next_notice(c, "textDocument/publishDiagnostics");
    assert_eq!(d["uri"], pair.uri(file));
    assert_eq!(d["version"], json!(version));
    d["diagnostics"].as_array().unwrap().clone()
}

fn missing(items: &[Value]) {
    assert_eq!(items.len(), 2, "{items:?}");
    for (item, line) in items.iter().zip([15, 25]) {
        assert_eq!(item["range"], span(line, 29, 35));
        assert_eq!(item["code"], "spec.missingMember");
        assert_eq!(item["source"], "rattle-tools");
        assert_eq!(item["severity"], 1);
        assert!(item["message"].is_string());
    }
}

#[test]
fn contract_over_stdio() {
    let pair = Pair::new();
    let mut c = Client::spawn();
    let init = c.start(&pair);
    let caps = init["capabilities"].as_object().unwrap();
    assert_eq!(caps.get("definitionProvider"), Some(&json!(true)));
    assert_eq!(
        caps["completionProvider"]["triggerCharacters"],
        json!(["."])
    );
    for name in [
        "renameProvider",
        "documentFormattingProvider",
        "codeActionProvider",
        "referencesProvider",
        "executeCommandProvider",
    ] {
        assert!(!caps.contains_key(name));
    }

    c.open(&pair, CALLER, BASE, 0);
    c.open(&pair, PROVIDER, SPEC, 1);
    for line in [15, 25] {
        assert_eq!(jump(&mut c, &pair, line), target(&pair, 7));
    }
    let dot = format!("{}{}", &BASE[..740], &BASE[751..]);
    c.change(&pair, CALLER, &dot, 1);
    assert_eq!(jump(&mut c, &pair, 25), Value::Null);
    let completion = |c: &mut Client| {
        let reply = c.request(42, "textDocument/completion", at(&pair, 25, 29));
        let result = &reply["result"];
        assert_eq!(result["isIncomplete"], true);
        result["items"].as_array().unwrap().clone()
    };
    let items = completion(&mut c);
    assert_eq!(items.len(), 1);
    let item = &items[0];
    assert_eq!(item["label"], "larger");
    assert_eq!(item["insertTextFormat"], 1);
    assert_eq!(
        item["textEdit"],
        json!({"newText":"larger","range":span(25,29,29)})
    );
    assert!(item.get("command").is_none() && item.get("additionalTextEdits").is_none());

    c.change(&pair, PROVIDER, &SPEC[..150], 2);
    assert!(completion(&mut c).is_empty());
    assert_eq!(jump(&mut c, &pair, 15), Value::Null);
    c.close(&pair, PROVIDER);
    assert_eq!(completion(&mut c), items);
    assert_eq!(jump(&mut c, &pair, 15), target(&pair, 7));
    c.finish();
    assert_eq!(fs::read_to_string(pair.0.join(CALLER)).unwrap(), BASE);
    assert_eq!(fs::read_to_string(pair.0.join(PROVIDER)).unwrap(), SPEC);
}

#[test]
fn unsaved_diagnostics() {
    let pair = Pair::new();
    let mut c = Client::spawn();
    c.start(&pair);
    c.open(&pair, CALLER, BASE, 0);
    assert!(diagnostics(&mut c, &pair, CALLER, Some(0)).is_empty());
    let both = |c: &mut Client, version| {
        assert!(diagnostics(c, &pair, PROVIDER, Some(version)).is_empty());
        diagnostics(c, &pair, CALLER, Some(0))
    };
    c.open(&pair, PROVIDER, &SPEC[..150], 1);
    let items = both(&mut c, 1);
    missing(&items);
    assert!(items.iter().all(|d| d.get("data").is_none()));
    for line in [15, 25] {
        assert_eq!(jump(&mut c, &pair, line), Value::Null);
    }
    c.change(&pair, PROVIDER, SPEC, 2);
    assert!(both(&mut c, 2).is_empty());
    assert_eq!(jump(&mut c, &pair, 25), target(&pair, 7));
    c.change(&pair, PROVIDER, &SPEC[..150], 3);
    missing(&both(&mut c, 3));
    c.close(&pair, PROVIDER);
    assert!(diagnostics(&mut c, &pair, PROVIDER, None).is_empty());
    assert!(diagnostics(&mut c, &pair, CALLER, Some(0)).is_empty());
    c.close(&pair, CALLER);
    assert!(diagnostics(&mut c, &pair, CALLER, None).is_empty());
    c.finish();
}

#[test]
fn refresh_closed_provider() {
    let pair = Pair::new();
    let file = pair.0.join(PROVIDER);
    fs::remove_file(&file).unwrap();
    let mut c = Client::spawn();
    c.start(&pair);
    fn warning(c: &mut Client) {
        let alert = next_notice(c, "window/showMessage");
        assert_eq!(alert["type"], 2);
        assert!(alert["message"].as_str().unwrap().contains(PROVIDER));
    }
    warning(&mut c);
    c.open(&pair, CALLER, BASE, 4);
    let caller = |c: &mut Client| diagnostics(c, &pair, CALLER, Some(4));
    assert!(caller(&mut c).is_empty());
    for line in [15, 25] {
        assert_eq!(jump(&mut c, &pair, line), Value::Null);
    }

    // A missed file notification must not keep an old location or absence alive.
    fs::write(&file, format!("-- 🦀\r\n{SPEC}")).unwrap();
    assert_eq!(jump(&mut c, &pair, 25), target(&pair, 8));
    assert!(caller(&mut c).is_empty());
    let refresh = |c: &mut Client, kind: u8| {
        c.notify(
            "workspace/didChangeWatchedFiles",
            json!({
                "changes":[{"uri":pair.uri(PROVIDER),"type":kind}]
            }),
        )
    };
    fs::write(&file, &SPEC[..150]).unwrap();
    refresh(&mut c, 2);
    missing(&caller(&mut c));
    fs::remove_file(&file).unwrap();
    refresh(&mut c, 3);
    warning(&mut c);
    assert!(caller(&mut c).is_empty());
    assert_eq!(jump(&mut c, &pair, 15), Value::Null);
    fs::write(&file, SPEC).unwrap();
    refresh(&mut c, 1);
    assert!(caller(&mut c).is_empty());
    assert_eq!(jump(&mut c, &pair, 15), target(&pair, 7));
    c.finish();
}

#[test]
fn query_shapes_and_spelling() {
    let pair = Pair::new();
    let mut c = Client::spawn();
    c.start(&pair);
    let raw = pair.uri(PROVIDER).replace("Lib.antt", "%4cib.antt");
    c.notify(
        "textDocument/didOpen",
        json!({"textDocument":{
            "uri":raw,"version":-1,"languageId":"antt","text":SPEC
        }}),
    );
    let first = next_notice(&mut c, "textDocument/publishDiagnostics");
    assert_eq!(first["uri"], raw);
    assert_eq!(first["version"], -1);
    let src = BASE.replacen("specs.larger", "{-🦀-}specs.larger", 1);
    c.open(&pair, CALLER, &src, 0);
    for method in ["textDocument/definition", "textDocument/completion"] {
        for position in [
            json!([15, 29]),
            json!({"line":15}),
            json!({"line":-1,"character":0}),
            json!({"line":15,"character":26}),
            json!({"line":800,"character":0}),
            json!({"line":15,"character":2147483648u32}),
        ] {
            let p = json!({"textDocument":{"uri":pair.uri(CALLER)},"position":position});
            let r = c.request(0, method, p);
            assert_eq!(r["error"]["code"], -32602, "{r}");
        }
    }
    for uri in [
        pair.uri("src/other.rt"),
        pair.uri("specs/Lib.core.antt"),
        pair.uri(CALLER).replace("/src/", "/x/%2e%2e/src/"),
        pair.uri(CALLER) + "#fragment",
    ] {
        let r = c.request(
            -1,
            "textDocument/definition",
            json!({
                "textDocument":{"uri":uri},"position":{"line":25,"character":29}
            }),
        );
        assert!(
            r.get("result") == Some(&Value::Null) || r["error"]["code"] == -32602,
            "{r}"
        );
    }
    let r = c.request(0, "textDocument/definition", at(&pair, 15, 35));
    assert_eq!(r["result"], json!({"uri":raw,"range":span(7,11,17)}));
    c.finish();
}

#[test]
fn diagnostic_data_distinguishes_reused_versions() {
    let pair = Pair::new();
    let mut c = Client::spawn();
    let init = json!({"rootUri":pair.uri(""),"capabilities":{
        "textDocument":{"publishDiagnostics":{"versionSupport":true,"dataSupport":true}}}});
    assert!(c.request("init", "initialize", init)["result"].is_object());
    c.notify("initialized", json!({}));
    c.open(&pair, CALLER, BASE, 0);
    assert!(diagnostics(&mut c, &pair, CALLER, Some(0)).is_empty());
    for opening in 1..=2 {
        c.open(&pair, PROVIDER, &SPEC[..150], 1);
        assert!(diagnostics(&mut c, &pair, PROVIDER, Some(1)).is_empty());
        let items = diagnostics(&mut c, &pair, CALLER, Some(0));
        missing(&items);
        for item in items {
            assert_eq!(
                item["data"],
                json!({
                    "callerOpen":1,"providerOpen":opening,"callerVersion":0,"providerVersion":1
                })
            );
        }
        c.close(&pair, PROVIDER);
        assert!(diagnostics(&mut c, &pair, PROVIDER, None).is_empty());
        assert!(diagnostics(&mut c, &pair, CALLER, Some(0)).is_empty());
    }
    c.finish();
}

#[test]
fn rapid_recovery_rearms_the_provider_warning() {
    let pair = Pair::new();
    fs::remove_file(pair.0.join(PROVIDER)).unwrap();
    let mut c = Client::spawn();
    c.start(&pair);
    assert_eq!(next_notice(&mut c, "window/showMessage")["type"], 2);

    // Every open makes the spec available. Closing it returns to a missing
    // file. The owner sees both transitions even when reports are coalesced.
    for _ in 0..20 {
        c.open(&pair, PROVIDER, SPEC, 1);
        c.close(&pair, PROVIDER);
        c.notify(
            "workspace/didChangeWatchedFiles",
            json!({
                "changes":[{"uri":pair.uri(PROVIDER),"type":3}]
            }),
        );
    }
    let barrier = c.request(10, "test/flush", json!({}));
    assert_eq!(barrier["error"]["code"], -32601);
    let warnings = c
        .notices
        .iter()
        .filter(|n| n["method"] == "window/showMessage")
        .count();
    assert_eq!(warnings, 20);
    assert_eq!(jump(&mut c, &pair, 25), Value::Null);
    c.finish();
}
