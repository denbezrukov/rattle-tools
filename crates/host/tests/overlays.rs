#![cfg(unix)]

use rattle_tools_host::{
    Event, FileInput, FilePosition, Limits, Location, Lookup, MAX_INPUT_BYTES, PairFile, PairInput,
    PairRoot, Session, Snapshot, Span, Unavailable, analyze,
};
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

const A: PairFile = PairFile::Caller;
const B: PairFile = PairFile::Provider;
const CALLER: &str = include_str!("../../../fixtures/m1/a/src/lib.rt");
const SPEC: &str = include_str!("../../../fixtures/m1/a/specs/Lib.antt");

struct Folder(PathBuf);
impl Folder {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("live-pair-{}-{id}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        fs::create_dir(dir.join("src")).unwrap();
        fs::create_dir(dir.join("specs")).unwrap();
        fs::write(dir.join(A.path()), CALLER).unwrap();
        fs::write(dir.join(B.path()), SPEC).unwrap();
        Self(dir)
    }
    fn root(&self) -> PairRoot {
        PairRoot::open(&self.0).unwrap()
    }
    fn session(&self) -> Session {
        Session::new(self.root())
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

fn open(file: PairFile, version: i32, text: &str) -> Event {
    Event::Open {
        file,
        version,
        text: text.into(),
    }
}

fn change(version: i32, text: &str) -> Event {
    Event::Change {
        file: B,
        version,
        text: text.into(),
    }
}

fn verify(snapshot: &Snapshot, provider: Result<&str, Unavailable>, expected: Lookup) {
    let source = snapshot.input();
    let fresh = PairInput::new(
        source.target(),
        FileInput::available(A.id(), CALLER),
        match provider {
            Ok(text) => FileInput::available(B.id(), text),
            Err(reason) => FileInput::unavailable(B.id(), reason),
        },
    )
    .unwrap();
    assert_eq!(source, &fresh);
    let observed = analyze(source, Limits::default());
    let reference = analyze(&fresh, Limits::default());
    assert_eq!(observed.coverage(), reference.coverage());
    assert_eq!(observed.diagnostics(), reference.diagnostics());
    for byte in [376, 740] {
        let p = FilePosition {
            target: source.target(),
            file: A.id(),
            byte,
        };
        assert_eq!(observed.definition(p).value, expected);
        assert_eq!(observed.complete(p), reference.complete(p));
    }
}

fn signature(text: &str, at: usize) -> Lookup {
    Lookup::Exact(Location {
        file: B.id(),
        span: Span::checked(text, at, at + 6).unwrap(),
    })
}

#[test]
fn unsaved_provider() {
    let dir = Folder::new();
    let mut s = dir.session();
    let jump = signature(SPEC, 161);
    let removed = &SPEC[..150];
    s.apply(open(A, 1, CALLER)).unwrap();
    let first = s.apply(open(B, 0, SPEC)).unwrap();
    verify(&first, Ok(SPEC), jump);
    let deleted = s.apply(change(1, removed)).unwrap();
    verify(&deleted, Ok(removed), Lookup::Absent);
    assert_eq!(dir.root().read().provider().text(), Ok(SPEC));
    verify(&s.apply(change(2, SPEC)).unwrap(), Ok(SPEC), jump);
    verify(
        &s.apply(change(3, removed)).unwrap(),
        Ok(removed),
        Lookup::Absent,
    );
    let closed = s.apply(Event::Close(B)).unwrap();
    verify(&closed, Ok(SPEC), jump);
    for snapshot in [&first, &deleted, &closed] {
        assert_eq!(snapshot.version(A), Some(1));
    }
    assert_eq!(first.version(B), Some(0));
    assert_eq!(closed.version(B), None);
    verify(&deleted, Ok(removed), Lookup::Absent);
}

#[test]
fn close_before_watcher() {
    let dir = Folder::new();
    let file = dir.0.join(B.path());
    let mut s = dir.session();
    let jump = signature(SPEC, 161);
    s.apply(open(A, 1, CALLER)).unwrap();
    s.apply(open(B, 1, SPEC)).unwrap();
    fs::write(&file, b"").unwrap();
    verify(&s.apply(Event::Refresh).unwrap(), Ok(SPEC), jump);
    fs::remove_file(&file).unwrap();
    verify(&s.apply(Event::Refresh).unwrap(), Ok(SPEC), jump);
    verify(
        &s.apply(Event::Close(B)).unwrap(),
        Err(Unavailable::Missing),
        Lookup::Unknown,
    );
    fs::write(&file, SPEC).unwrap();
    verify(&s.apply(Event::Refresh).unwrap(), Ok(SPEC), jump);

    s.apply(open(B, 1, "")).unwrap();
    let moved = format!("{}-- note\n{}", &SPEC[..150], &SPEC[150..]);
    let replacement = dir.0.join("replacement");
    fs::write(&replacement, &moved).unwrap();
    fs::rename(replacement, file).unwrap();
    verify(
        &s.apply(Event::Close(B)).unwrap(),
        Ok(&moved),
        signature(&moved, 169),
    );
}

#[test]
fn separate_windows() {
    let dir = Folder::new();
    let mut left = dir.session();
    let mut right = dir.session();
    for window in [&mut left, &mut right] {
        window.apply(open(A, 1, CALLER)).unwrap();
        window.apply(open(B, 1, SPEC)).unwrap();
    }
    let old_left = left.snapshot();
    let saved = right.snapshot();
    assert_ne!(old_left.stamp(), saved.stamp());
    left.apply(change(2, "")).unwrap();
    verify(&left.snapshot(), Ok(""), Lookup::Absent);
    verify(&right.snapshot(), Ok(SPEC), signature(SPEC, 161));
    assert_eq!(saved, right.snapshot());
    assert_eq!(old_left.input(), &dir.root().read());
}

#[test]
fn rejects_invalid_transitions_without_losing_ownership() {
    let dir = Folder::new();
    let mut s = dir.session();
    let initial = s.snapshot();
    assert!(s.apply(change(1, "")).is_err());
    assert!(s.apply(Event::Close(B)).is_err());
    assert_eq!(s.snapshot(), initial);
    let first = s.apply(open(B, 1, SPEC)).unwrap();
    for event in [open(B, 2, ""), change(0, ""), change(1, "")] {
        assert!(s.apply(event).is_err());
        assert_eq!(s.snapshot(), first);
    }
    let latest = s.apply(change(9, SPEC)).unwrap();
    assert_eq!(latest.input(), first.input());
    assert_ne!(latest.stamp(), first.stamp());
    assert_eq!(latest.version(B), Some(9));
    s.apply(Event::Close(B)).unwrap();
    let reopened = s.apply(open(B, 1, SPEC)).unwrap();
    assert_ne!(reopened.stamp(), first.stamp());
}

#[test]
fn unavailable_overlay_still_owns_its_slot() {
    let dir = Folder::new();
    let mut s = dir.session();
    s.apply(open(B, 1, &"a".repeat(MAX_INPUT_BYTES + 1)))
        .unwrap();
    verify(
        &s.apply(Event::Refresh).unwrap(),
        Err(Unavailable::TooLarge),
        Lookup::Unknown,
    );
    verify(&s.apply(change(2, "")).unwrap(), Ok(""), Lookup::Absent);
    assert!(s.apply(change(1, SPEC)).is_err());
    verify(
        &s.apply(Event::Close(B)).unwrap(),
        Ok(SPEC),
        signature(SPEC, 161),
    );
}

#[test]
fn caller_and_provider_can_both_be_dirty() {
    let dir = Folder::new();
    let mut s = dir.session();
    fs::remove_file(dir.0.join(A.path())).unwrap();
    let caller = CALLER.replace("larger", "greater");
    let provider = SPEC.replace("larger", "greater");
    s.apply(open(A, 0, &caller)).unwrap();
    s.apply(open(B, 1, &provider)).unwrap();
    let both = s.apply(Event::Refresh).unwrap();
    assert_eq!(both.input().caller().text(), Ok(caller.as_str()));
    assert_eq!(both.input().provider().text(), Ok(provider.as_str()));
    assert!(
        analyze(both.input(), Limits::default())
            .diagnostics()
            .is_empty()
    );
    let one = s.apply(Event::Close(A)).unwrap();
    assert_eq!(one.input().caller().text(), Err(Unavailable::Missing));
    assert_eq!(one.input().provider().text(), Ok(provider.as_str()));
    assert_eq!(one.version(A), None);
    assert_eq!(one.version(B), Some(1));
}

#[test]
fn counts_openings_per_document_in_either_order() {
    let dir = Folder::new();
    for (first, other) in [(A, B), (B, A)] {
        let mut s = dir.session();
        assert_eq!(s.snapshot().open_generation(first), 0);
        let before = s.apply(open(first, 0, "")).unwrap();
        assert_eq!(before.open_generation(first), 1);
        assert_eq!(before.open_generation(other), 0);
        let both = s.apply(open(other, 0, "")).unwrap();
        assert_eq!(both.open_generation(other), 1);
        let changed = s
            .apply(Event::Change {
                file: first,
                version: 1,
                text: " ".into(),
            })
            .unwrap();
        assert_eq!(changed.open_generation(first), 1);
        s.apply(Event::Close(first)).unwrap();
        let reopened = s.apply(open(first, 0, "")).unwrap();
        assert_eq!(reopened.open_generation(first), 2);
        assert_eq!(reopened.open_generation(other), 1);
        assert_ne!(both.stamp(), reopened.stamp());
        assert_eq!(both.input(), reopened.input());
    }
}
