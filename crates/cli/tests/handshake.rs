#![cfg(unix)]

mod support;
use serde_json::{Value, json};
use std::fs;
use std::io::Write;
use std::process::{Command, Stdio};
use support::{BASE, BINARY, CALLER, Client, PROVIDER, Pair, SPEC};

#[test]
fn explicit_pair_only() {
    for args in [
        vec!["lsp"],
        vec!["lsp", "--pair", "--workspace", "."],
        vec!["lsp", "--pair", "--stdio"],
    ] {
        let out = Command::new(BINARY).args(args).output().unwrap();
        assert_eq!(out.status.code(), Some(2));
        assert!(out.stdout.is_empty());
        assert!(String::from_utf8_lossy(&out.stderr).contains("lsp --pair"));
    }
}

#[test]
fn stdio_lifecycle() {
    for provider_first in [true, false] {
        let pair = Pair::new();
        let mut c = Client::spawn();
        let result = if provider_first {
            c.start(&pair)
        } else {
            let init = json!({"jsonrpc":"2.0","id":"init 🦀","method":"initialize","params":{
                "processId":null,"capabilities":{"general":{"positionEncodings":["utf-8","utf-16"]}},
                "workspaceFolders":[{"name":"a β","uri":pair.uri("")}]
            }});
            c.frame(&serde_json::to_vec(&init).unwrap(), 1);
            let reply = c.response(json!("init 🦀"));
            c.notify("initialized", json!({}));
            reply["result"].clone()
        };
        assert_eq!(result["serverInfo"]["name"], "rattle-tools");
        assert_eq!(result["serverInfo"]["version"], env!("CARGO_PKG_VERSION"));
        let caps = &result["capabilities"];
        assert_eq!(caps["positionEncoding"], "utf-16");
        assert_eq!(caps["textDocumentSync"], 1);
        assert!(caps.get("documentFormattingProvider").is_none());
        let mut order = [(CALLER, BASE), (PROVIDER, SPEC)];
        if provider_first {
            order.reverse()
        }
        for (file, text) in order {
            c.open(&pair, file, text, 0);
        }
        for other in ["src/lib.rs", "specs/Lib.core.antt"] {
            c.open(&pair, other, "outside", 1);
            c.change(&pair, other, "unrelated", 2);
            c.close(&pair, other);
        }
        c.change(&pair, PROVIDER, "-- unsaved 🦀", 1);
        for (file, _) in order {
            c.close(&pair, file);
        }
        let reply = c.request(37, "unavailable/example", json!({}));
        assert_eq!(reply["error"]["code"], -32601);
        for notice in &c.notices {
            if notice["method"] == "textDocument/publishDiagnostics" {
                assert!(
                    [pair.uri(CALLER), pair.uri(PROVIDER)]
                        .contains(&notice["params"]["uri"].as_str().unwrap().to_string())
                );
            }
        }
        c.finish();
        assert_eq!(fs::read_to_string(pair.0.join(CALLER)).unwrap(), BASE);
        assert_eq!(fs::read_to_string(pair.0.join(PROVIDER)).unwrap(), SPEC);
    }
}

#[test]
fn malformed_payload_does_not_consume_the_next_frame() {
    let pair = Pair::new();
    let mut c = Client::spawn();
    c.start(&pair);
    for (i, (body, code)) in [
        (b"{".as_slice(), -32700),
        (b"\xff", -32700),
        (b"[]", -32600),
        (br#"{"jsonrpc":"1.0","id":null,"method":"other"}"#, -32600),
        (br#"{"jsonrpc":"2.0","method":false}"#, -32600),
        (br#"{"jsonrpc":"2.0","id":false,"method":"exit"}"#, -32600),
        (
            br#"{"jsonrpc":"2.0","method":"shutdown","result":null}"#,
            -32600,
        ),
    ]
    .into_iter()
    .enumerate()
    {
        c.frame(body, 3);
        let error = c.response(Value::Null);
        assert_eq!(error["error"]["code"], code);
        let id = format!("{i} β");
        assert_eq!(
            c.request(id, "test/unsupported", json!({}))["error"]["code"],
            -32601
        );
    }
    c.finish();
}

#[test]
fn rejects_ambiguous_or_unusable_roots() {
    let pair = Pair::new();
    let root = pair.uri("");
    let folder = json!({"uri":root,"name":"one"});
    let other = json!({"uri":pair.uri("src"),"name":"other"});
    for extra in [
        json!({}),
        json!({"rootUri":null}),
        json!({"workspaceFolders":[]}),
        json!({"workspaceFolders":[folder,folder]}),
        json!({"workspaceFolders":[other],"rootUri":root}),
        json!({"rootUri":"https://example.invalid/"}),
        json!({"rootUri":"file://remote.invalid/path"}),
        json!({"rootUri":pair.uri(CALLER)}),
        json!({"rootUri":pair.uri("absent")}),
        json!({"rootUri":format!("{root}?query")}),
        json!({"rootUri":format!("{root}#fragment")}),
        json!({"rootUri":format!("{root}src/%2e.")}),
        json!({"rootUri":format!("{root}%2Fsrc")}),
    ] {
        let mut c = Client::spawn();
        let mut params = json!({"capabilities":{},"processId":null});
        params
            .as_object_mut()
            .unwrap()
            .extend(extra.as_object().unwrap().clone());
        let error = c.request(0, "initialize", params);
        assert_eq!(error["error"]["code"], -32602, "{extra}");
        assert!(!error["error"]["message"].as_str().unwrap().is_empty());
        assert!(c.notices.is_empty());
    }
}

#[test]
fn initialization_and_shutdown_order() {
    let pair = Pair::new();
    let mut c = Client::spawn();
    let early = c.request(-1, "textDocument/definition", json!({}));
    assert_eq!(early["error"]["code"], -32002);
    c.start(&pair);
    c.notify("rattle/unknown", json!({}));
    c.send(json!({"jsonrpc":"2.0","id":0,"result":null}));
    let second = c.request(
        "-1",
        "initialize",
        json!({"processId":null,"capabilities":{},"rootUri":pair.uri("")}),
    );
    assert_eq!(second["error"]["code"], -32600);
    c.finish();
}

#[test]
fn ambiguous_framing_fails_closed() {
    for data in [
        "Content-Length: 2\r\ncontent-length: 2\r\n\r\n{}",
        "Content-Length: 67108864\r\n\r\n",
        "Content-Length: 9\r\n\r\nabc",
        "X-Only: none\r\n\r\n",
        &format!("X: {}\r\nContent-Length: 2\r\n\r\n{{}}", "a".repeat(8192)),
    ] {
        let mut child = Command::new(BINARY)
            .args(["lsp", "--pair"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let _ = child.stdin.as_mut().unwrap().write_all(data.as_bytes());
        let out = child.wait_with_output().unwrap();
        assert_eq!(out.status.code(), Some(2));
        assert!(out.stdout.is_empty());
        assert!(String::from_utf8_lossy(&out.stderr).contains("frame"));
    }
}

#[test]
fn rejects_duplicate_fields_and_invalid_capabilities() {
    let pair = Pair::new();
    let mut c = Client::spawn();
    for caps in [json!([]), json!(false), json!("client")] {
        let result = c.request(
            7,
            "initialize",
            json!({"capabilities":caps,"rootUri":pair.uri("")}),
        );
        assert_eq!(result["error"]["code"], -32602, "{caps}");
    }
    c.start(&pair);
    for invalid in [
        br#"{"jsonrpc":"2.0","id":4,"id":"4","method":"shutdown"}"#.as_slice(),
        br#"{"jsonrpc":"2.0","id":1,"method":"other","method":"shutdown"}"#,
        br#"{"jsonrpc":"1.0","jsonrpc":"2.0","method":"shutdown","id":1}"#,
    ] {
        c.frame(invalid, 2);
        let result = c.response(Value::Null);
        assert_eq!(result["error"]["code"], -32600);
    }
    c.finish();
}

#[test]
fn rejects_duplicate_workspace_choices() {
    let pair = Pair::new();
    let mut c = Client::spawn();
    let root = serde_json::to_string(&pair.uri("")).unwrap();
    let other = serde_json::to_string(&pair.uri("src")).unwrap();
    for choices in [
        format!(r#""rootUri":{other},"rootUri":{root}"#),
        format!(r#""workspaceFolders":[{{"name":"x","uri":{other},"uri":{root}}}]"#),
    ] {
        let init = format!(
            r#"{{"jsonrpc":"2.0","method":"initialize","id":9,"params":{{"capabilities":{{}},{choices}}}}}"#
        );
        c.frame(init.as_bytes(), 5);
        let reply = c.recv();
        assert_eq!(reply["error"]["code"], -32600);
        assert!(reply["id"].is_null());
    }
    c.start(&pair);
    c.finish();
}

#[test]
fn incompatible_encoding_consumes_just_one_frame() {
    let pair = Pair::new();
    let mut c = Client::spawn();
    c.start(&pair);
    let request = br#"{"jsonrpc":"2.0","method":"rattle/unknown","id":9}"#;
    for charset in ["utf-16", "UTF8", "UTF-8"] {
        c.write(
            format!("Content-Type: application/vscode-jsonrpc; charset={charset}\r\n").as_bytes(),
            3,
        );
        c.frame(request, 7);
        let reply = c.recv();
        if charset == "utf-16" {
            assert_eq!(reply["error"]["code"], -32700);
            assert!(reply["id"].is_null());
        } else {
            assert_eq!(reply["error"]["code"], -32601);
            assert_eq!(reply["id"], 9);
        }
    }
    c.finish();
}

#[test]
fn positional_arrays_cannot_claim_a_workspace() {
    let pair = Pair::new();
    let mut c = Client::spawn();
    let valid = json!({"processId":null,"workspaceFolders":[{"name":"a","uri":pair.uri("")}],
        "clientInfo":{"name":"editor","version":"1"},
        "capabilities":{"general":{"positionEncodings":["utf-8","utf-16"]},
            "experimental":{"lists":[[1,2],["a","b"]]},"extensionField":[{}]},
        "initializationOptions":[{"languages":["rattle","antt"]}]});
    for replacement in [
        json!({"capabilities":[null,null,null,null,null,null]}),
        json!({"capabilities":[{},null,null,null,{"positionEncodings":["utf-16"]},null]}),
        json!({"capabilities":{"general":[null,null,null,null]}}),
        json!({"clientInfo":["editor","1"]}),
        json!({"capabilities":{"textDocument":{"definition":[null,null]}}}),
        json!({"capabilities":{"textDocument":{"completion":{"completionItem":{"resolveSupport":[["data"]]}}}}}),
    ] {
        let mut bad = valid.clone();
        bad.as_object_mut()
            .unwrap()
            .extend(replacement.as_object().unwrap().clone());
        let reply = c.request(1, "initialize", bad);
        assert_eq!(reply["error"]["code"], -32602, "{replacement}");
        assert!(c.notices.is_empty());
    }
    let retry = c.request(2, "initialize", valid);
    assert_eq!(
        retry["result"]["capabilities"]["positionEncoding"],
        "utf-16"
    );
    c.notify("initialized", json!({}));
    c.finish();
}

fn replay_client(pair: &Pair, name: &str, folders: bool) -> Client {
    let mut c = Client::spawn();
    let init = c.request(
        "init",
        "initialize",
        json!({
            "processId":null,"clientInfo":{"name":name},
            "capabilities":{"workspace":{"workspaceFolders":folders}},
            "workspaceFolders":[{"name":"pair","uri":pair.uri("")}]
        }),
    );
    assert!(init["result"].is_object(), "{init}");
    c.notify("initialized", json!({}));
    c
}

fn replay_request(c: &Client) -> Value {
    let req = c.recv();
    assert_eq!(req["method"], "workspace/workspaceFolders", "{req}");
    assert!(req["params"].is_null());
    assert!(req["id"].is_string());
    req["id"].clone()
}

fn replay_query(c: &mut Client, pair: &Pair, method: &str) -> Value {
    c.request(
        "query",
        method,
        json!({
            "textDocument":{"uri":pair.uri(CALLER)},"position":{"line":25,"character":31}
        }),
    )
}

#[test]
fn zed_replay_waits_for_unsaved_peer_in_either_order() {
    for name in ["Zed", "Zed Preview"] {
        replay_unsaved_pair(name);
    }
}

fn replay_unsaved_pair(name: &str) {
    let pair = Pair::new();
    let removed = SPEC.split_once("abbrev pub").unwrap().0;
    for (first, second) in [
        ((CALLER, BASE), (PROVIDER, removed)),
        ((PROVIDER, removed), (CALLER, BASE)),
    ] {
        let mut c = replay_client(&pair, name, true);
        c.open(&pair, "src/lib.rs", "unrelated", 0);
        c.open(&pair, first.0, first.1, 0);
        let id = replay_request(&c);
        c.send(json!({"jsonrpc":"2.0","id":"other","result":[{"name":"pair","uri":pair.uri("")}]}));
        for method in ["textDocument/definition", "textDocument/completion"] {
            let refused = replay_query(&mut c, &pair, method);
            assert_eq!(refused["error"]["code"], -32803, "{refused}");
        }
        assert!(c.notices.is_empty());
        // No round trip is needed once both buffers are live.
        c.open(&pair, second.0, second.1, 0);
        for (file, count) in [(PROVIDER, 0), (CALLER, 2)] {
            let msg = c.recv();
            assert_eq!(msg["method"], "textDocument/publishDiagnostics");
            assert_eq!(msg["params"]["uri"], pair.uri(file));
            assert_eq!(
                msg["params"]["diagnostics"].as_array().unwrap().len(),
                count
            );
        }
        c.send(json!({"jsonrpc":"2.0","id":id,"result":null}));
        let answer = replay_query(&mut c, &pair, "textDocument/definition");
        assert_eq!(answer.get("result"), Some(&Value::Null));
        assert!(c.finish().is_empty());
    }
}

#[test]
fn zed_replay_confirms_the_closed_provider_and_latest_caller() {
    let pair = Pair::new();
    let mut c = replay_client(&pair, "Zed", true);
    c.open(&pair, CALLER, "unsaved draft", 0);
    let id = replay_request(&c);
    c.change(&pair, CALLER, BASE, 1);
    c.send(json!({"jsonrpc":"2.0","id":id,"result":[{"name":"pair","uri":pair.uri("")}]}));
    let report = c.recv();
    assert_eq!(report["method"], "textDocument/publishDiagnostics");
    assert_eq!(report["params"]["uri"], pair.uri(CALLER));
    assert_eq!(report["params"]["version"], 1);
    assert_eq!(report["params"]["diagnostics"], json!([]));
    let answer = replay_query(&mut c, &pair, "textDocument/definition");
    assert_eq!(answer["result"]["uri"], pair.uri(PROVIDER));
    assert_eq!(
        answer["result"]["range"]["start"],
        json!({"line":7,"character":11})
    );
    assert!(c.finish().is_empty());
}

#[test]
fn zed_replay_rejects_mismatched_folders_until_both_files_open() {
    let pair = Pair::new();
    let mut c = replay_client(&pair, "Zed", true);
    c.open(&pair, CALLER, BASE, 0);
    let id = replay_request(&c);
    c.send(json!({"jsonrpc":"2.0","id":id,"result":[{"name":"other","uri":pair.uri("src")}]}));
    let warning = c.recv();
    assert_eq!(warning["method"], "window/showMessage");
    assert!(
        warning["params"]["message"]
            .as_str()
            .unwrap()
            .contains("both")
    );
    // A duplicate success cannot overwrite a failed confirmation.
    c.send(json!({"jsonrpc":"2.0","id":id,"result":[{"name":"pair","uri":pair.uri("")}]}));
    let answer = replay_query(&mut c, &pair, "textDocument/definition");
    assert_eq!(answer["error"]["code"], -32803);
    assert!(c.notices.is_empty());
    c.open(&pair, PROVIDER, SPEC, 0);
    let answer = replay_query(&mut c, &pair, "textDocument/definition");
    assert_eq!(answer["result"]["uri"], pair.uri(PROVIDER));
    c.finish();
}

#[test]
fn zed_replay_ignores_invalid_envelopes_and_allows_shutdown() {
    let pair = Pair::new();
    let mut c = replay_client(&pair, "Zed", true);
    c.open(&pair, CALLER, BASE, 0);
    let id = replay_request(&c);
    let folders = json!([{"name":"pair","uri":pair.uri("")}]);
    c.send(json!({"id":id,"result":folders}));
    c.send(json!({"jsonrpc":"2.0","id":id,"result":folders,"error":null}));
    c.send(json!({"jsonrpc":"2.0","id":id,"result":folders,"params":{}}));
    let answer = replay_query(&mut c, &pair, "textDocument/definition");
    assert_eq!(answer["error"]["code"], -32803);
    assert!(c.finish().is_empty());
}

#[test]
fn zed_replay_refreshes_a_closed_provider_before_the_first_report() {
    let pair = Pair::new();
    let mut c = replay_client(&pair, "Zed", true);
    c.open(&pair, CALLER, BASE, 0);
    let id = replay_request(&c);
    // Disk can change after initialization even without a watcher.
    fs::write(
        pair.0.join(PROVIDER),
        SPEC.split_once("abbrev pub").unwrap().0,
    )
    .unwrap();
    c.send(json!({"jsonrpc":"2.0","id":id,"result":[{"name":"pair","uri":pair.uri("")}]}));
    let report = c.recv();
    assert_eq!(report["method"], "textDocument/publishDiagnostics");
    assert_eq!(report["params"]["uri"], pair.uri(CALLER));
    assert_eq!(report["params"]["diagnostics"].as_array().unwrap().len(), 2);
    assert!(c.finish().is_empty());
}

#[test]
fn zed_replay_ignores_positional_response_errors() {
    let pair = Pair::new();
    let mut c = replay_client(&pair, "Zed", true);
    c.open(&pair, CALLER, BASE, 0);
    let id = replay_request(&c);
    c.send(json!({"jsonrpc":"2.0","id":id,"error":[-32601,"not an object",null]}));
    c.send(json!({"jsonrpc":"2.0","id":id,"result":[{"name":"pair","uri":pair.uri("")}]}));
    let report = c.recv();
    assert_eq!(report["method"], "textDocument/publishDiagnostics");
    assert_eq!(report["params"]["uri"], pair.uri(CALLER));
    assert_eq!(report["params"]["diagnostics"], json!([]));
    assert!(c.finish().is_empty());
}

#[test]
fn zed_replay_requires_negotiated_support() {
    let pair = Pair::new();
    for (name, folders) in [
        ("Zed", false),
        ("Zed Preview", false),
        ("Zed Example", true),
        ("other", true),
    ] {
        let mut c = replay_client(&pair, name, folders);
        c.open(&pair, CALLER, BASE, 0);
        let answer = replay_query(&mut c, &pair, "textDocument/definition");
        assert_eq!(answer["result"]["uri"], pair.uri(PROVIDER));
        c.finish();
    }
}
