#![cfg(unix)]

use rattle_tools_host::{
    Event, FilePosition, Limits, Location, Lookup, PairFile, PairRoot, PublishError, Session,
    Snapshot, Span, Work, analyze,
};
use std::path::Path;
use std::sync::Barrier;
use std::thread;

const A: PairFile = PairFile::Caller;
const B: PairFile = PairFile::Provider;
const CALLER: &str = include_str!("../../../fixtures/m1/a/src/lib.rt");
const SPEC: &str = include_str!("../../../fixtures/m1/a/specs/Lib.antt");

fn open(file: PairFile, text: &str) -> Event {
    Event::Open {
        file,
        version: 1,
        text: text.into(),
    }
}

fn window() -> Session {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/m1/a");
    let mut s = Session::new(PairRoot::open(&dir).unwrap());
    s.apply(open(A, CALLER)).unwrap();
    s.apply(open(B, SPEC)).unwrap();
    s
}

fn change(version: i32, text: &str) -> Event {
    Event::Change {
        file: B,
        version,
        text: text.into(),
    }
}

fn jump(snap: &Snapshot) -> Lookup {
    let input = snap.input();
    analyze(input, Limits::default())
        .definition(FilePosition {
            target: input.target(),
            file: A.id(),
            byte: 740,
        })
        .value
}

fn signature(text: &str) -> Lookup {
    let start = text.find("larger").unwrap();
    Lookup::Exact(Location {
        file: B.id(),
        span: Span::checked(text, start, start + 6).unwrap(),
    })
}

// Finish an older worker only after committing the answer to a later request.
fn finish_late(s: &mut Session, old: Work, expected_old: Lookup, expected_new: Lookup) {
    let release = Barrier::new(2);
    let mut sent = Vec::new();
    let (fresh, late) = thread::scope(|scope| {
        let handle = scope.spawn(|| {
            old.run(|snap, _| {
                release.wait();
                let result = jump(snap);
                assert_eq!(result, expected_old);
                result
            })
        });
        let newer = s.work().run(|snap, _| jump(snap));
        let fresh = s.publish(newer, |value| sent.push(value));
        release.wait();
        let late = s.publish(handle.join().unwrap(), |value| sent.push(value));
        (fresh, late)
    });
    assert_eq!(fresh, Ok(()));
    assert_eq!(late, Err(PublishError::ContentModified));
    assert_eq!(sent, [expected_new]);
    assert_eq!(sent[0], jump(&s.snapshot()));
}

#[test]
fn late_provider_result() {
    let mut s = window();
    s.apply(change(2, &SPEC[..150])).unwrap();
    let old = s.take_background().unwrap();
    s.apply(change(3, SPEC)).unwrap();
    finish_late(&mut s, old, Lookup::Absent, signature(SPEC));
}

#[test]
fn reopened_version_one() {
    for (file, text) in [(A, CALLER), (B, SPEC)] {
        let mut s = window();
        let old = s.work();
        let before = s.snapshot();
        s.apply(Event::Close(file)).unwrap();
        let after = s.apply(open(file, text)).unwrap();
        assert_eq!(before.input(), after.input());
        assert_eq!(before.version(file), after.version(file));
        assert!(!s.is_current(before.stamp()));
        finish_late(&mut s, old, signature(SPEC), signature(SPEC));
    }
}

#[test]
fn cancelled_request() {
    let mut s = window();
    let first = s.work();
    assert!(first.cancellation().cancel());
    let skipped = first.run(|_, _| panic!("started after cancellation"));
    assert_eq!(
        s.publish(skipped, |_: ()| panic!("sent")),
        Err::<(), _>(PublishError::Cancelled)
    );

    // Cancellation after computation still wins until the final send decision.
    let old = s.work();
    let token = old.cancellation();
    let done = old.run(|snap, _| jump(snap));
    assert!(token.cancel());
    assert!(!token.cancel());
    s.apply(change(2, SPEC)).unwrap();
    assert_eq!(s.publish(done, |v| v), Err(PublishError::Cancelled));

    let next = s.work();
    let token = next.cancellation();
    let answer = next.run(|_, _| 42);
    assert_eq!(
        s.publish(answer, |v| {
            assert!(!token.cancel());
            v
        }),
        Ok(42)
    );
    assert!(!token.cancel());
}

#[test]
fn cancellation_during_computation() {
    let mut s = window();
    let work = s.work();
    let token = work.cancellation();
    let phase = Barrier::new(2);
    let done = thread::scope(|scope| {
        let worker = scope.spawn(|| {
            work.run(|_, status| {
                phase.wait();
                phase.wait();
                assert!(status.is_cancelled());
                true
            })
        });
        phase.wait();
        let won = token.cancel();
        phase.wait();
        assert!(won);
        worker.join().unwrap()
    });
    assert_eq!(s.publish(done, |v| v), Err(PublishError::Cancelled));
}

#[test]
fn moved_export_and_matching_versions_in_another_window() {
    let mut s = window();
    let original = s.work();
    let moved = format!("-- shifted 🦀\r\n{SPEC}");
    s.apply(change(2, &moved)).unwrap();
    finish_late(&mut s, original, signature(SPEC), signature(&moved));

    let mut second = window();
    second.apply(change(2, &moved)).unwrap();
    assert_eq!(s.snapshot().input(), second.snapshot().input());
    assert!(!s.is_current(second.snapshot().stamp()));
    finish_late(&mut s, second.work(), signature(&moved), signature(&moved));
}

#[test]
fn only_background_work_is_coalesced() {
    let mut s = window();
    assert!(s.take_background().is_some());
    let request = s.work();
    s.apply(Event::Refresh).unwrap();
    assert!(s.apply(change(1, "")).is_err());
    assert!(s.take_background().is_none());

    let old = request.run(|snap, _| jump(snap));
    s.apply(change(2, SPEC)).unwrap();
    assert_eq!(s.publish(old, |v| v), Err(PublishError::ContentModified));
    let middle = s.work();
    assert!(s.apply(change(2, "")).is_err());
    s.apply(change(3, &SPEC[..150])).unwrap();
    s.apply(change(4, SPEC)).unwrap();
    let background = s.take_background().unwrap();
    assert!(s.take_background().is_none());
    let answer = background.run(|snap, _| (snap.version(B), jump(snap)));
    assert_eq!(s.publish(answer, |v| v), Ok((Some(4), signature(SPEC))));
    finish_late(&mut s, middle, signature(SPEC), signature(SPEC));
}

#[test]
fn caller_coordinates_are_never_replayed() {
    let mut s = window();
    let old = s.work();
    s.apply(Event::Change {
        file: A,
        version: 2,
        text: format!("// moved caller coordinates\n{CALLER}").into(),
    })
    .unwrap();
    finish_late(&mut s, old, signature(SPEC), Lookup::NoSite);
}

#[test]
fn restored_disk_bytes_do_not_revive_old_work() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("saved-provider-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    fs::create_dir(dir.join("specs")).unwrap();
    let path = dir.join(B.path());
    fs::write(&path, SPEC).unwrap();
    let mut s = Session::new(PairRoot::open(&dir).unwrap());
    s.apply(open(A, CALLER)).unwrap();
    let original = s.work();
    assert_eq!(jump(&s.snapshot()), signature(SPEC));

    fs::remove_file(&path).unwrap();
    s.apply(Event::Refresh).unwrap();
    let missing = s.take_background().unwrap();
    assert_eq!(jump(&s.snapshot()), Lookup::Unknown);
    fs::write(&path, SPEC).unwrap();
    s.apply(Event::Refresh).unwrap();
    fs::remove_dir_all(&dir).unwrap();

    finish_late(&mut s, missing, Lookup::Unknown, signature(SPEC));
    finish_late(&mut s, original, signature(SPEC), signature(SPEC));
}

#[test]
fn pending_survives_an_unchanged_refresh() {
    let mut s = window();
    assert!(s.take_background().is_some());
    let latest = s.apply(change(2, &SPEC[..150])).unwrap();
    s.apply(Event::Refresh).unwrap();
    assert!(s.apply(change(2, SPEC)).is_err());

    let work = s
        .take_background()
        .expect("the removal still needs analysis");
    let done = work.run(|snap, _| (snap.stamp().clone(), jump(snap)));
    assert_eq!(
        s.publish(done, |v| v),
        Ok((latest.stamp().clone(), Lookup::Absent))
    );
    assert!(s.take_background().is_none());
}
