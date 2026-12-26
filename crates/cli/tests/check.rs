use serde_json::Value;
use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};

const BINARY: &str = env!("CARGO_BIN_EXE_rattle-tools");
const CALLER: &str = include_str!("../../../fixtures/m1/a/src/lib.rt");
const PROVIDER: &str = include_str!("../../../fixtures/m1/a/specs/Lib.antt");
const BROKEN_UNAVAILABLE: &[u8] = include_bytes!("../../../fixtures/m1/check.json");

struct Pair(PathBuf);

impl Pair {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        let folder = std::env::temp_dir().join(format!("check 🦀 {} {id}", std::process::id()));
        fs::create_dir(&folder).unwrap();
        fs::create_dir(folder.join("src")).unwrap();
        fs::create_dir(folder.join("specs")).unwrap();
        Self(folder)
    }

    fn set(&self, caller: &str, provider: Option<&[u8]>) {
        fs::write(self.0.join("src/lib.rt"), caller).unwrap();
        let path = self.0.join("specs/Lib.antt");
        if let Some(text) = provider {
            fs::write(path, text).unwrap();
        } else if path.exists() {
            fs::remove_file(path).unwrap();
        }
    }

    fn bytes(&self) -> [Option<Vec<u8>>; 2] {
        ["src/lib.rt", "specs/Lib.antt"].map(|name| {
            let path = self.0.join(name);
            path.exists().then(|| fs::read(path).unwrap())
        })
    }

    fn run(&self, json: bool, explicit: bool, expected: i32) -> Output {
        let before = self.bytes();
        let mut cmd = Command::new(BINARY);
        cmd.args(["check", "--pair"]);
        if json {
            cmd.arg("--json");
        }
        if explicit {
            cmd.current_dir(self.0.join("src"))
                .arg("--workspace")
                .arg(&self.0);
        } else {
            cmd.current_dir(&self.0);
        }
        let out = cmd.output().unwrap();
        assert_eq!(out.status.code(), Some(expected), "{out:?}");
        assert!(out.stderr.is_empty(), "{out:?}");
        assert_eq!(self.bytes(), before);
        out
    }

    fn report(&self, status: i32) -> Value {
        let bytes = self.run(true, false, status).stdout;
        assert_eq!(bytes, self.run(true, true, status).stdout);
        let report: Value = serde_json::from_slice(&bytes).unwrap();
        let human = String::from_utf8(self.run(false, true, status).stdout).unwrap();
        assert!(human.to_lowercase().contains("pair"));
        assert_eq!(report["schemaVersion"], 1);
        assert_eq!(report["scope"], "pair");
        assert_eq!(report["coverage"]["passes"].as_array().unwrap().len(), 6);
        for omitted in [
            "type checking",
            "proof verification",
            "project discovery",
            "edits",
        ] {
            assert!(human.contains(omitted));
            assert!(
                report["excludedCapabilities"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|e| e == omitted)
            );
        }
        for issue in report["diagnostics"].as_array().unwrap() {
            assert_eq!(issue["severity"], "error");
            assert!(issue["edits"].as_array().unwrap().is_empty());
            for field in ["path", "code", "origin", "message"] {
                let text = issue[field].as_str().unwrap();
                assert!(!text.is_empty() && human.contains(text), "{human}");
            }
        }
        report
    }
}

impl Drop for Pair {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

#[test]
fn check_matrix() {
    let dir = Pair::new();
    dir.set(CALLER, Some(PROVIDER.as_bytes()));
    let base = dir.report(0);
    assert_eq!(base["inputs"]["examined"], 2);
    assert_eq!(base["coverage"]["complete"], true);
    assert!(base["diagnostics"].as_array().unwrap().is_empty());

    dir.set(CALLER, Some(&PROVIDER.as_bytes()[..150]));
    let removed = dir.report(1);
    assert_eq!(removed["coverage"]["complete"], true);
    assert_eq!(removed["diagnostics"].as_array().unwrap().len(), 2);
    for (i, start) in [376, 740].into_iter().enumerate() {
        let d = &removed["diagnostics"][i];
        assert_eq!(d["path"], "src/lib.rt");
        assert_eq!(d["code"], "spec.missingMember");
        assert_eq!(d["start"], start);
        assert_eq!(d["end"], start + 6);
    }

    assert_eq!(&CALLER[634..643], "x.score()");
    let mut broken = CALLER.to_owned();
    broken.drain(634..643);
    dir.set(&broken, Some(PROVIDER.as_bytes()));
    let local = dir.report(1);
    assert_eq!(local["diagnostics"][0]["code"], "syntax.expectedExpression");
    assert_eq!(local["coverage"]["complete"], false);
    assert_eq!(local["inputs"]["blocked"], 0);

    dir.set(CALLER, None);
    let unavailable = dir.report(2);
    assert_eq!(unavailable["inputs"]["blocked"], 1);
    assert_eq!(unavailable["diagnostics"].as_array().unwrap().len(), 1);
    assert_eq!(unavailable["diagnostics"][0]["code"], "scope.unavailable");

    dir.set(&broken, None);
    dir.report(2);
    // Hand-reviewed example. The missing provider sorts ahead of the caller.
    assert_eq!(dir.run(true, false, 2).stdout, BROKEN_UNAVAILABLE);
}

#[test]
fn unsupported_limited_and_invalid_sources() {
    let dir = Pair::new();
    dir.set(CALLER, Some(b"pub use Another.*\n"));
    assert_eq!(dir.report(2)["diagnostics"][0]["code"], "scope.unsupported");
    dir.set(CALLER, Some(b"\xff"));
    assert_eq!(
        dir.report(2)["coverage"]["passes"][1]["reason"],
        "invalidUtf8"
    );
    dir.set(CALLER, Some(b"pub x : (\n"));
    assert_eq!(
        dir.report(1)["coverage"]["passes"][4]["status"],
        "invalidSource"
    );
    let nested = format!("fn f() {{ {}{} }}", "(".repeat(300), ")".repeat(300));
    dir.set(&nested, Some(PROVIDER.as_bytes()));
    assert_eq!(dir.report(2)["coverage"]["passes"][2]["status"], "limited");
}

#[test]
fn rejects_ambiguous_invocations() {
    let dir = Pair::new();
    dir.set(CALLER, Some(PROVIDER.as_bytes()));
    let before = dir.bytes();
    for args in [
        &[][..],
        &["check"],
        &["format", "--pair"],
        &["check", "--json"],
        &["check", "--pair", "--fix"],
        &["check", "--pair", "src/lib.rt"],
        &["check", "--pair", "--pair"],
        &["check", "--pair", "--workspace"],
        &["check", "--pair", "--workspace", "--json"],
        &["check", "--pair", "--json", "--json"],
        &["check", "--pair", "--workspace", ".", "--workspace", "."],
    ] {
        let out = Command::new(BINARY)
            .args(args)
            .current_dir(&dir.0)
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(2), "{args:?}");
        assert!(out.stdout.is_empty());
        assert!(
            String::from_utf8(out.stderr)
                .unwrap()
                .contains("check --pair")
        );
        assert_eq!(dir.bytes(), before);
    }
}

#[test]
fn explains_incomplete_invocations() {
    for (args, reason) in [
        (&["check"][..], "requires --pair"),
        (&["format"], "Unsupported command"),
        (&["check", "--pair", "--workspace"], "requires a directory"),
        (&["check", "--pair", "--pair"], "duplicate"),
    ] {
        let out = Command::new(BINARY).args(args).output().unwrap();
        assert_eq!(out.status.code(), Some(2));
        let message = String::from_utf8(out.stderr).unwrap();
        assert!(message.contains(reason), "{message}");
        assert!(message.contains("check --pair"));
        assert!(out.stdout.is_empty());
    }
}

#[test]
fn prints_byte_offsets_after_unicode() {
    let dir = Pair::new();
    let prefix = "// 🦀\r\n";
    dir.set(
        &format!("{prefix}{CALLER}"),
        Some(&PROVIDER.as_bytes()[..150]),
    );
    let report = dir.report(1);
    let start = prefix.len() + 376;
    assert_eq!(report["diagnostics"][0]["start"], start);
    assert_eq!(report["diagnostics"][0]["end"], start + 6);
    let human = String::from_utf8(dir.run(false, false, 1).stdout).unwrap();
    assert!(human.contains(&format!("src/lib.rt [{start},{})", start + 6)));

    dir.set(CALLER, None);
    let human = String::from_utf8(dir.run(false, false, 2).stdout).unwrap();
    assert!(human.contains("1 diagnostic ("));
}

#[cfg(unix)]
#[test]
fn rejects_a_read_only_output_descriptor() {
    let dir = Pair::new();
    for spec in [PROVIDER.as_bytes(), &PROVIDER.as_bytes()[..150]] {
        dir.set(CALLER, Some(spec));
        let before = dir.bytes();
        for json in [true, false] {
            let mut cmd = Command::new(BINARY);
            cmd.args(["check", "--pair"]).current_dir(&dir.0);
            if json {
                cmd.arg("--json");
            }
            // The child can read from this descriptor, but cannot write to it.
            let sink = fs::File::open(dir.0.join("src/lib.rt")).unwrap();
            let out = cmd.stdout(sink).output().unwrap();
            assert_eq!(out.status.code(), Some(2), "{out:?}");
            assert!(
                String::from_utf8(out.stderr)
                    .unwrap()
                    .contains("write the pair report")
            );
            assert_eq!(dir.bytes(), before);
            dir.run(json, false, i32::from(spec.len() == 150));
        }
    }
}
