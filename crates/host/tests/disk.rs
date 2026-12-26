#![cfg(unix)]

use rattle_tools_host::{Limits, MAX_INPUT_BYTES, PairFile, PairRoot, Unavailable, analyze};
use std::fs;
use std::os::unix::fs::{DirBuilderExt, symlink};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

const CALLER: &str = include_str!("../../../fixtures/m1/a/src/lib.rt");
const PROVIDER: &str = include_str!("../../../fixtures/m1/a/specs/Lib.antt");

struct Folder(PathBuf);

impl Folder {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("pair {}-{id} 🦀", std::process::id()));
        fs::DirBuilder::new().mode(0o700).create(&dir).unwrap();
        let folder = Self(dir);
        fs::create_dir_all(folder.root().join("src")).unwrap();
        fs::create_dir(folder.root().join("specs")).unwrap();
        fs::write(folder.caller(), CALLER).unwrap();
        fs::write(folder.provider(), PROVIDER).unwrap();
        folder
    }
    fn root(&self) -> PathBuf {
        self.0.join("root")
    }
    fn caller(&self) -> PathBuf {
        self.root().join("src/lib.rt")
    }
    fn provider(&self) -> PathBuf {
        self.root().join("specs/Lib.antt")
    }
    fn open(&self) -> PairRoot {
        PairRoot::open(&self.root()).unwrap()
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

#[test]
fn authorized_pair() {
    let dir = Folder::new();
    for decoy in [
        "src/lib.rs",
        "build.rs",
        "MODULE.bazel",
        "specs/Lib.core.antt",
        "sdk/nested/src/lib.rt",
    ] {
        let path = dir.root().join(decoy);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, b"\xff").unwrap();
    }
    let root = dir.open();
    let pair = root.read();
    assert_eq!(pair.caller().text(), Ok(CALLER));
    assert_eq!(pair.provider().text(), Ok(PROVIDER));
    assert_eq!(pair.caller().id(), PairFile::Caller.id());
    assert_eq!(pair.provider().id(), PairFile::Provider.id());
    let analysis = analyze(&pair, Limits::default());
    assert!(analysis.coverage().is_complete());
    assert!(analysis.diagnostics().is_empty());

    fs::remove_file(dir.provider()).unwrap();
    assert_eq!(root.read().provider().text(), Err(Unavailable::Missing));
    fs::write(dir.provider(), "new text").unwrap();
    assert_eq!(root.read().provider().text(), Ok("new text"));
    assert_eq!(pair.provider().text(), Ok(PROVIDER));
    assert_eq!(fs::read_to_string(dir.caller()).unwrap(), CALLER);
}

#[test]
fn outside_root() {
    let dir = Folder::new();
    let root = dir.open();
    let other = dir.0.join("root-other");
    fs::create_dir(&other).unwrap();
    fs::write(other.join("lib.rt"), "outside").unwrap();
    fs::write(other.join("Lib.antt"), "outside").unwrap();
    fs::remove_file(dir.provider()).unwrap();
    symlink(other.join("Lib.antt"), dir.provider()).unwrap();
    assert_eq!(root.read().provider().text(), Err(Unavailable::Aliased));
    fs::remove_file(dir.provider()).unwrap();
    symlink("Lib.antt", dir.provider()).unwrap();
    fs::rename(dir.root().join("src"), dir.0.join("old")).unwrap();
    symlink(other, dir.root().join("src")).unwrap();
    let pair = root.read();
    assert_eq!(pair.caller().text(), Err(Unavailable::Aliased));
    assert_eq!(pair.provider().text(), Err(Unavailable::Aliased));
}

#[test]
fn rejects_aliases_even_within_the_root() {
    let dir = Folder::new();
    fs::remove_file(dir.caller()).unwrap();
    fs::hard_link(dir.provider(), dir.caller()).unwrap();
    let pair = dir.open().read();
    assert_eq!(pair.caller().text(), Err(Unavailable::Aliased));
    assert_eq!(pair.provider().text(), Err(Unavailable::Aliased));
    fs::remove_file(dir.caller()).unwrap();
    symlink("../specs/Lib.antt", dir.caller()).unwrap();
    let pair = dir.open().read();
    assert_eq!(pair.caller().text(), Err(Unavailable::Aliased));
    assert_eq!(pair.provider().text(), Ok(PROVIDER));
}

#[test]
fn retains_the_selected_folder() {
    let dir = Folder::new();
    let root = dir.open();
    let other = Folder::new();
    fs::write(other.caller(), "unrelated").unwrap();
    fs::rename(dir.root(), dir.0.join("saved")).unwrap();
    symlink(other.root(), dir.root()).unwrap();
    assert_eq!(root.read().caller().text(), Ok(CALLER));
    assert!(PairRoot::open(&dir.root()).is_err());
    assert!(PairRoot::open(&dir.root().join(".")).is_err());
    assert!(PairRoot::open(&other.caller()).is_err());
    assert!(PairRoot::open(Path::new("")).is_err());
}

#[test]
fn preserves_available_input_and_local_diagnostics() {
    let dir = Folder::new();
    let root = dir.open();
    fs::write(dir.provider(), [0xff]).unwrap();
    fs::write(dir.caller(), "fn f() { g(, b); }").unwrap();
    let pair = root.read();
    assert_eq!(pair.provider().text(), Err(Unavailable::InvalidUtf8));
    let analysis = analyze(&pair, Limits::default());
    assert!(!analysis.coverage().is_complete());
    let codes: Vec<_> = analysis
        .diagnostics()
        .iter()
        .map(|d| d.diagnostic.code)
        .collect();
    assert!(codes.contains(&"syntax.expectedExpression"));
    assert!(codes.contains(&"scope.unavailable"));
    assert!(!codes.contains(&"spec.missingMember"));
    fs::remove_file(dir.caller()).unwrap();
    fs::create_dir(dir.caller()).unwrap();
    fs::write(dir.provider(), "").unwrap();
    let pair = root.read();
    assert_eq!(pair.caller().text(), Err(Unavailable::NotRegular));
    assert_eq!(pair.provider().text(), Ok(""));
}

#[test]
fn checks_byte_limit_before_decoding() {
    let dir = Folder::new();
    let root = dir.open();
    let data = "𐐀".repeat(MAX_INPUT_BYTES / 4);
    fs::write(dir.caller(), &data).unwrap();
    assert!(root.read().caller().text() == Ok(data.as_str()));
    let large = fs::File::create(dir.caller()).unwrap();
    large.set_len(MAX_INPUT_BYTES as u64 + 1).unwrap();
    let pair = root.read();
    assert_eq!(pair.caller().text(), Err(Unavailable::TooLarge));
    assert_eq!(pair.provider().text(), Ok(PROVIDER));
}
