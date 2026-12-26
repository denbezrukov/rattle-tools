//! Independent protocol examples for the release measurement driver.
#[path = "../examples/measure_pair.rs"]
#[allow(dead_code)]
mod measure;
use measure::{Fault, check, p95};
use serde_json::json;

#[test]
fn nearest_rank_p95() {
    assert_eq!(p95(&[]), None);
    assert_eq!(p95(&[7]), Some(7));
    assert_eq!(p95(&(1..=100).rev().collect::<Vec<_>>()), Some(95));
    assert_eq!(p95(&(1..=101).collect::<Vec<_>>()), Some(96));
    assert_eq!(p95(&[3, 5, 2, 4, 1]), Some(5));
}

#[test]
fn reject_stale_samples() {
    let current = json!({"jsonrpc":"2.0","id":9,"result":{
        "uri":"file:///pair/specs/Lib.antt",
        "range":{"start":{"line":7,"character":11},"end":{"line":7,"character":17}}
    }});
    assert_eq!(check(&current, &current), Ok(()));
    for wrong in [json!(8), json!("9")] {
        let mut old = current.clone();
        old["id"] = wrong;
        assert_eq!(check(&current, &old), Err(Fault::Stale));
    }
    let mut changed = current.clone();
    changed["result"]["range"]["end"]["character"] = json!(18);
    assert_eq!(check(&current, &changed), Err(Fault::Incorrect));
    let failure =
        |code: i32| json!({"jsonrpc":"2.0","id":9,"error":{"code":code,"message":"failure"}});
    assert_eq!(check(&current, &failure(-32800)), Err(Fault::Canceled));
    assert_eq!(check(&current, &failure(-32801)), Err(Fault::Stale));
    assert_eq!(check(&current, &failure(-32603)), Err(Fault::Incorrect));
}

#[test]
fn old_provider_and_close_cannot_clear_the_caller() {
    let provider = json!({"jsonrpc":"2.0","method":"textDocument/publishDiagnostics",
        "params":{"uri":"file:///pair/specs/Lib.antt","version":5,"diagnostics":[]}});
    let clear = json!({"jsonrpc":"2.0","method":"textDocument/publishDiagnostics",
        "params":{"uri":"file:///pair/src/lib.rt","version":3,"diagnostics":[]}});
    let mut earlier = provider.clone();
    earlier["params"]["version"] = json!(4);
    assert_eq!(check(&provider, &earlier), Err(Fault::Stale));
    assert!(check(&provider, &clear).is_err());
    let mut closed = clear.clone();
    closed["params"].as_object_mut().unwrap().remove("version");
    assert_eq!(check(&clear, &closed), Err(Fault::Stale));
    let mut errors = clear.clone();
    let error = json!({"code":"spec.missingMember",
        "data":{"callerOpen":2,"providerOpen":2,"callerVersion":3,"providerVersion":4}});
    errors["params"]["diagnostics"] = json!([error, error]);
    for key in [
        "callerOpen",
        "providerOpen",
        "callerVersion",
        "providerVersion",
    ] {
        let mut old = errors.clone();
        old["params"]["diagnostics"][1]["data"][key] = json!(1);
        assert_eq!(check(&errors, &old), Err(Fault::Stale));
    }
}

#[test]
fn completion_must_preserve_the_closing_brace() {
    let point = json!({"line":25,"character":29});
    let current = json!({"jsonrpc":"2.0","id":6,"result":{"isIncomplete":true,"items":[{
        "label":"larger","insertTextFormat":1,
        "textEdit":{"newText":"larger","range":{"start":point,"end":point}}
    }]}});
    let mut bad = current.clone();
    bad["result"]["items"][0]["textEdit"]["range"]["end"]["character"] = json!(30);
    assert_eq!(check(&current, &bad), Err(Fault::Incorrect));
    let mut bad = current.clone();
    bad["result"]["items"][0]["textEdit"]["newText"] = json!("larger}");
    assert_eq!(check(&current, &bad), Err(Fault::Incorrect));
    assert_eq!(check(&current, &current), Ok(()));
}

#[test]
fn frames_are_bounded_and_truncation_is_not_eof() {
    let mut stream = &b"Content-Length: 2\r\n\r\n{}Content-Length: 2\r\n\r\n[]"[..];
    assert_eq!(measure::read_frame(&mut stream).unwrap(), Some(json!({})));
    assert_eq!(measure::read_frame(&mut stream).unwrap(), Some(json!([])));
    assert!(measure::read_frame(&mut stream).unwrap().is_none());
    for bytes in [
        "Content-Length: 2\r\n\r\n{",
        "Content-Length: 1\r\n\r\n}",
        "Content-Length: 0\r\n\r\n",
        "Content-Length: 65537\r\n\r\n",
        "Content-Length: 2\r\nContent-Length: 2\r\n\r\n{}",
        "Content-Length: -1\r\n\r\n",
    ] {
        assert!(measure::read_frame(&mut bytes.as_bytes()).is_err());
    }
}
