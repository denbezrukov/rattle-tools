# Replaying the M1 editor workflow

Use this procedure on a private, disposable copy of [the LF pair](../../fixtures/m1/a).
It tests structure and qualified local specification members. It does not check proofs.
The [original plan](../superpowers/plans/2026-12-20-live-contract-navigation.md#local-editors)
and [editor checks](../superpowers/plans/2026-12-21-editor-delivery.md#shared-run-for-tasks-16-17-and-18)
define what each adapter must show. Passing this harness alone leaves every UI result open.

## Check the reference behavior first

From a clean checkout, stage the locked dependencies in advance. Disconnect the network.
On Linux or macOS run the following commands. Require the named cases to run and pass.

```sh
cargo test --locked --offline -p rattle-tools --test workflow
cargo test --locked --offline -p rattle-tools --bin rattle-tools out_of_order_replies
cargo test --locked --offline -p rattle-tools --bin rattle-tools provider_recovers_while_reports_are_held
cargo test --workspace --locked --offline
```

[The transcript](../../fixtures/m1/session.jsonl) is a list of expected states.
It contains two versions (caller then provider), two query sites
(byte, zero-based line, UTF-16 column), their provider spans, one completion
(word, start, end) at the second site, all errors (file, code, start, end), coverage
and the disk exit code for a copy with the same bytes. Byte ranges are half-open.
A null version means closed. A null result means no destination or no suggestion.
The runner checks the actual edits, reports and child exits. Provider diagnostics precede
the corresponding caller report. Closing a document first sends an unversioned clear.
Unavailable input produces a warning in the editor and an input error in the disk report.

Use [the reviewed navigation rows](../research/navigation.csv) to check Base.
Start one continuous session for the first eight rows. Use a fresh pair for each remaining row.

| State | Action and result |
|---|---|
| Base | Open `specs/Lib.antt` and `src/lib.rt`. Both caller names at bytes 376 and 740 select the signature at [161,167). The equation at 190 adds no duplicate. |
| Dot, Restore | Delete caller [740,751). Complete after `specs.` at (25,29). One `larger` inserts before the brace. No jump from the brace. Restore Base. |
| Remove, Undo | Delete provider [150,222) without saving. Expect exactly two `spec.missingMember` errors at (15,29–35) and (25,29–35), no jumps and no `larger`. Undo and check both clears. |
| RemoveAgain, Close, Reopen | Repeat Remove, discard the provider edit and reopen. Check recovery to the saved definition. Observe the actual versions, even if they repeat. |
| MoveProvider | Insert `-- note` followed by LF at provider byte 150. Both locations move to [169,175). |
| MoveCaller | Insert `let _spare: u64 = 0; ` at caller byte 630. The second use moves to 761 and still starts at (25,29). |
| Break | Delete caller [634,643). Expect a syntax error on the comma at 634. The later `max` starts at 676 and the member at 731 still jumps. |
| Rename | Replace both occurrences of `larger` in each buffer with `greater`. Only `greater` is offered. Both uses target [161,168). |
| Unavailable | In a separate copy remove the saved provider before starting the real server. Expect incomplete coverage, no invented missing-member errors and no successful jump. |

During unsaved Remove run `rattle-tools check --pair --workspace DIR --json`.
It should exit 0 on the saved pair, then 1 on a separate copy with the edited bytes.
The transcript test checks path, span, severity, code, origin and coverage against a fresh analysis.

## Prepare a private test launcher

Use a fresh editor profile without secrets or unrelated documents. Disable auto-save
and format-on-save. These traces contain full source, editor configuration and paths.
Keep the launcher, configuration, executable and traces outside the opened project.
Use your own reviewed binaries. Never select a binary or command from a project file.

```sh
set -eu
umask 077
lab=$(mktemp -d)
lab=$(cd "$lab" && pwd -P)
export CARGO_TARGET_DIR="$lab/build"
cargo build --offline --release --locked -p rattle-tools --bin rattle-tools
cargo build --offline --locked -p rattle-tools --example delay_proxy
cp -R fixtures/m1/a "$lab/pair"
printf 'Open only %s/pair\n' "$lab"
```

For each trial run the following block in the same shell with one mode from the table.
Point the adapter's trusted user setting at the printed executable. It must invoke
`delay_proxy lsp --pair` with no other arguments. Select only the saved pair as the root.
The launcher reads a private file beside its own executable. It never consults workspace
settings or environment variables for the mode or server path.

```sh
mode=--hold-other
trial=$(mktemp -d "$lab/trial.XXXXXX")
install -m 700 "$lab/build/debug/examples/delay_proxy" "$trial/delay_proxy"
python3 - "$lab" "$trial" "$mode" <<'PY'
from pathlib import Path
import json, sys
lab, trial = map(Path, sys.argv[1:3])
with (trial / "delay_proxy.json").open("x") as f:
    json.dump(dict(server=str(lab/"build/release/rattle-tools"),
                   workspace=str(lab/"pair"), fixture="m1/a",
                   mode=sys.argv[3], timeoutMs=120000), f)
print(trial / "delay_proxy")
PY
```

| Mode | Required observations |
|---|---|
| `--pass` | Frames pass unchanged in both directions. Accept a current Dot response, verify insertion and undo. Also test ordinary diagnostics. |
| `--omit-completion` | Only the initialization result loses `completionProvider`. Check for actionable guidance while coloring still works. |
| `--hold-other` | Wait for the first successful Dot response to be held. Type `other` before the brace. Check that the old reply is delivered only after the entire change reached the server pipe. |
| `--hold-larg` | Repeat with `larg`. A fresh request may offer `larger`. Identify it by ID and leave it unaccepted. |
| `--hold-provider` | Keep Dot unchanged. After hold, do Remove in the provider. Require delivery of the old reply and no `larger` in a fresh query. Record any focus loss. |
| `--hold-diagnostics` | Begin in Base. Do Remove. Wait for the two caller errors to be held. Undo. The relay checks the provider version before both the errors and the clear. It drains the original server stream in order. |

Each connection creates one private JSONL file in `$trial`. Start with both files open.
In hold modes use the exact URI prefix from initialization followed by the two literal
relative paths. Wait for versioned reports for both files before starting the edit.
For completion, observe whether typing the dot triggers the request. Invoke it manually if needed.
In another shell follow the file for that connection with `tail -f` in the private directory.
Wait for `side` to equal `hold` **before** making the next edit. A hold starts the test.
Inspect the trace after closing the editor.

- Check `spawn`, the absolute path and arguments, session, server PID and the original pair.
  Match `from_client` to `to_server` and `from_server` to `to_client`.
  Preserve order within a direction except for the one completion being delayed.
  Use `atMicros` as elapsed time within a connection. A write proves forwarding.
  Confirm processing separately through a response or versioned publication.
- For a held suggestion match the request, reply, `hold`, full change, `release` and single
  delivery by session and typed ID. A cancellation must still pass through immediately.
  Verify one terminal response per request, including unrelated IDs. A client dropping
  an already delivered response differs from the server suppressing an obsolete worker.
- A missing hold, changed opening, timeout, lost connection or missing delivery cannot pass.
  The deadline runs from startup in hold modes (default 30 seconds, maximum one hour).
  Inspect `shutdown`, its response, `exit` and the final `stop` record. Record an editor
  killing the process early separately. Never join two sessions to complete a trial.

## Verify the buffer and UI

Record each local edit independently of the wire. An editor may coalesce a deletion
and a restoration. Attempt acceptance if an old suggestion is visible. Fail an obsolete
insertion or any transient deletion of the typed prefix. If focus loss dismissed the list,
record that and test a visible item separately. A screenshot cannot prove byte equality.
Export the in-memory caller to a private file without saving over the pair. Compare
from the repository root with this command. Set `word` to `larger` for current acceptance,
`other` or `larg` for the two typing tests and the empty string for provider-only Remove.

```sh
word=other
python3 - "$trial/caller-after.rt" "$word" <<'PY'
from pathlib import Path
import hashlib, sys
a = Path("fixtures/m1/a/src/lib.rt").read_bytes()
assert len(a) == 1323 and a[740:751] == b"larger x y "
assert sys.argv[2] in ("", "larger", "other", "larg")
expected = a[:740] + sys.argv[2].encode("ascii") + a[751:]
actual = Path(sys.argv[1]).read_bytes()
print(len(actual), hashlib.sha256(actual).hexdigest())
if actual != expected:
    raise SystemExit("Caller bytes changed")
PY
cmp fixtures/m1/a/src/lib.rt "$lab/pair/src/lib.rt"
cmp fixtures/m1/a/specs/Lib.antt "$lab/pair/specs/Lib.antt"
```

Run these additional checks for each client.

1. Open each language first in a fresh session. Check coloring, exact UI selections,
   the two error ranges and clearing. Confirm one server handles both files.
   Keep another window on the unchanged disk pair. Verify separate sessions.
   Check an ordinary Rust file and an excluded `.core.antt` file.
2. With `--pass` and a visible current suggestion, keep focus on the caller. Make
   provider-only Remove in the background. Attempt acceptance immediately,
   then in a fresh trial after the provider acknowledgment. Check local and wire
   order, including any pending interval. Repeat without Remove and require success.
3. Restart during unsaved Remove. Record both replayed texts, readiness and the
   first navigation attempt during replay. A temporary refusal or a queued request
   is acceptable. A stale Base jump or false clear fails. Require both errors.
   In a separate caller-only restart require a correct jump before any provider open.
4. Discard without undo after both errors were visible, then repeat immediately
   after Remove. Record any coalescing, provider close and recovery on the next query.
   Count recovery only if the server saw the dirty provider. In diagnostic mode
   check for stale reappearance after applying the clear.
5. Test a missing binary and the omitted capability separately. Require actionable
   setup guidance and independent coloring. Try a harmless workspace override
   with no executable in the project. Verify the actual launch. Restore the trusted
   setup and repeat the jump.

Record the OS, client build, profile, adapter revision, binary hashes, worktree,
launch method, trigger, session, request IDs, UI state and evidence for each observation.
Mark an unobservable interval or an unattributable response **unverified**. Keep the
raw traces private. Use sanitized evidence in any shared report.
