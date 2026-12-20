# Live Contract Navigation Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal** — Follow a Rattle contract to an AnTT declaration, edit that declaration without saving and see the unchanged caller update correctly in VS Code, IntelliJ IDEA and Zed.

**Architecture** — One portable Rust library analyzes immutable input pairs. A host owns disk access, open buffers and revisions. The read-only CLI and one stdio language server per editor workspace consume the same queries.

**Tech stack** — Cargo workspace, Rust, typed LSP over stdio, TypeScript for VS Code, Kotlin for IntelliJ IDEA and a Rust/Wasm launcher for Zed.

**Spec** — Read [the project plan](../../plan.md#live-contract-navigation-in-milestone-1) and [the research demonstration](../../research/README.md#the-first-demonstration). These tasks describe future work. All tasks start open.

**Review** — The [proposed factory checkpoints](../specs/2026-12-20-factory-design.md#milestone-checkpoints) begin with a local M0 rehearsal before the first product PR. Review the combined results of 01–03 and reassess at 08, 12 and 15. Use manual handoff until publication controls are verified. Each merge needs independent review and explicit human approval of the current change.

## Global constraints

- Prove the workflow on macOS arm64 with the compiler, Bazel and AnTT absent. Prepare build tools and dependencies separately. The installed workflow must run offline.
- Use only the explicitly selected pair under one authorized root. Never execute project files, load a repository-selected binary, request a download or register ordinary Rust files.
- Keep source text immutable per revision. Use half-open UTF-8 bytes internally, full-text synchronization and zero-based UTF-16 positions on the wire. Keep protocol and machine output free of logs.
- Keep the portable library independent of filesystem, process, network, editor SDK, serialization and async runtime dependencies. No persistent daemon.
- The milestone checks structure and qualified local specification members. Report that scope explicitly. A successful check makes no claim about proof, types or the whole project.
- Defer project discovery, general call and parameter resolution, re-exports, Find Usages, hover and proof links to milestone 2. Defer fixes, formatting and public release packaging to milestone 3.

## Review focus

| Failure a user could encounter | Required behavior | Owner |
|---|---|---|
| A non-BMP character or CRLF moves a reported span | The editor selects exactly the intended identifier. Invalid edit boundaries are rejected. | 02, 07 |
| A brace inside a comment or literal ends a clause early | Keep the exact inner range or mark damage if framing is uncertain. | 03–05 |
| Temporary damage looks like a removed export | Only proven absence creates a missing-member finding. | 06, 08, 10 |
| A watcher trails close or a second window has a different buffer | Restore current disk state on close and isolate sessions. | 09, 11, 15 |
| A stale result arrives after undo or a reopened document reuses version 1 | Publish only current results and never apply the delayed edit. | 12, 14–18 |

---

## Work order and ownership

| Stage | Tasks | Exit evidence |
|---|---|---|
| [Core](#core) | 01–08 | Both contract sites resolve in memory. A malformed body preserves later navigation. |
| [Host and CLI](#host-and-cli) | 09–12 | Disk checks report the correct coverage and exit status. Live transitions match fresh analysis. |
| [Language server](#language-server) | 13–15 | A real subprocess passes the cross-language transcript. A controlled worker proves the publisher drops obsolete results. |
| [Local editors](#local-editors) | 16–18 | Each client uses one server for both files and passes the same manual checks. |
| [Measurements and sign-off](#measurements-and-sign-off) | 19–20 | Comparable release measurements and three recorded client runs on the same revision. |

The **Needs** line names direct prerequisites. Once 03 has merged, tasks 04 and 06 are eligible even if 02 is still open. After 09, task 10 and the live session work are eligible. After 15, the adapters and benchmarking are eligible. Serialize overlapping edits, including registrations in `lib.rs`, manifests and locks. Refresh and retest the second change on the integrated base.

All paths are relative to the repository root unless a task gives a directory. The proposed workspace has three packages. `crates/core` owns text, syntax and analysis. `crates/host` owns input selection and snapshots. `crates/cli` owns `rattle-tools`, reporting and protocol transport. The host re-exports the portable query API for the binary and its integration tests. New modules go in the named package’s `src/` and are registered in its `lib.rs` or `main.rs`. Register new packages in the root `Cargo.toml`, update `Cargo.lock` when dependencies change and commit each reviewed task separately.

For each Rust test target below, add the named test first, run the given command once to see the specified failure, then run it again after implementation. A missing tool or zero matching tests is not evidence. Use the full target rather than filtering to a single assertion. Run `cargo test --workspace --locked` before closing each stage. The commands below become available as their tasks land.

Developers may add test inputs and cases, including the vectors, reports and transcripts in 02, 10 and 15. Compare them independently against the approved behavior. A candidate cannot certify its own expected answers. Review new expectations or promotion to the trusted suite in a separate human-approved change before relying on them.

## Fixture contract

Use the Git blobs in `rattle/tests/programs/separate/a/` at [3237c1496bb7566637d2bacf51c67d8c984d4e56](https://github.com/anthropics/rattle/tree/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/tests/programs/separate/a). All offsets in this table refer to the unmodified LF files. Each case starts fresh unless a sequence says otherwise. Mutation instructions use byte offsets to construct test buffers. Send full text to the server.

| Case | Input or operation | Expected observation |
|---|---|---|
| Base | Caller `src/lib.rt`, 1,323 bytes. Provider `specs/Lib.antt`, 222 bytes. | Caller `[376,382)` and `[740,746)` both target provider `[161,167)`. Equation head `[190,196)` adds no second completion. |
| Dot | Delete caller `[740,751)`, leaving `specs.}`. | Completion at byte 740 offers `larger` once. Definition on the brace gives no result. |
| Remove | Delete provider `[150,222)`, including the signature and its equation. | Base caller has exactly two `spec.missingMember` errors. Neither site jumps. With the Dot caller, completion omits `larger`. |
| Move | Insert `-- note\n` at provider byte 150. Separately insert `let _spare: u64 = 0; ` at caller byte 630. | Provider target becomes `[169,175)`. The second caller use becomes `[761,767)` while its wire start stays (25, 29). |
| Break | Delete caller `[634,643)` so the first argument of the call in `best` is missing. | Flag the comma at `[634,635)`. The following `max` name is at `[676,679)` and `[731,737)` still jumps to the provider. |
| Rename | Replace both provider spellings and both caller member names with `greater` in memory. | Only `greater` is offered. Both revised uses jump to `[161,168)`. No special treatment of the baseline spelling. |
| Unavailable | Deny the provider read or remove it in a temporary copy. | Coverage is incomplete with a reason. No false missing-member diagnostics. |

## Core

### Task 01 — Freeze the two input files and introduce checked spans

**Needs** — None. **Files** — Root `Cargo.toml`, `Cargo.lock`, `rust-toolchain.toml`, `.gitattributes`, `fixtures/m1/`, `crates/core/Cargo.toml`, `crates/core/src/{lib,text}.rs` and `crates/core/tests/source.rs`.

- [ ] Create the workspace and `rattle-tools-core` package on a recorded stable Rust toolchain. Pin the tested release. Add `pinned_inputs` and `checked_spans`. Require the exact sizes and tokens above, including `assert_eq!(&caller[740..746], "larger");`. Reject reversed spans, out-of-bounds offsets and cuts inside `≡`.
- [ ] Run `cargo test -p rattle-tools-core --test source`. Check that the missing fixture or checked span API explains the failure.
- [ ] Copy the two original blobs unmodified to `fixtures/m1/a/{src/lib.rt,specs/Lib.antt}`. Preserve headers and LF bytes via `.gitattributes`. Record the upstream pin, paths, blob IDs and applicable licensing in `fixtures/m1/README.md` with the license and notices alongside it. Keep fixture reads in tests. With a local checkout, run `python3 docs/research/replay.py /path/to/anthropics/rattle` to check the original endpoints before deriving test data.
- [ ] Implement `Span::checked(text: &str, start: usize, end: usize) -> Result<Span, RangeError>` with checked conversion to `u32` and UTF-8 boundaries. Define `FileId` and `TargetId` as distinct newtypes. Allow a zero-width span at EOF.
- [ ] Rerun the test. Verify `git hash-object --no-filters fixtures/m1/a/src/lib.rt fixtures/m1/a/specs/Lib.antt` gives `c036b08b5dd022f51c2407de0084afdebe561ef9` and `40da35cf50d32c965fb98c8b64a2a478716e3cf9` in order. Compare with the independently approved upstream objects. Confirm that a one-byte edit to a disposable copy fails that comparison even if the developer updates a snapshot. Commit the reproducible fixture and spans.

### Task 02 — Translate file bytes and editor positions

**Needs** — 01. **Files** — `crates/core/src/positions.rs`, `crates/core/tests/positions.rs`, `fixtures/m1/positions.tsv`.

- [ ] Add `position_round_trips` with Base bytes 376 → (15, 29), 740 → (25, 29), 746 → (25, 35), provider 161 → (7, 11). Converting the caller to CRLF moves byte 740 to 765 with the same wire position.
- [ ] Add `boundary_policy` with LF, CR, CRLF, empty and final lines, U+2028/U+2029, combining marks, an astral scalar and overlong columns. Run `cargo test -p rattle-tools-core --test positions` and observe the missing conversions.
- [ ] Implement `LineIndex::new(text: &'a str) -> Result<LineIndex<'a>, RangeError>`, `position(&self, byte: u32) -> Result<Position, RangeError>` and `offset(&self, pos: Position) -> Result<u32, RangeError>` on an index tied to its source. Count UTF-16 units. Clamp overlong columns to line end. Reject non-existent lines and split scalars, surrogate pairs or CRLF boundaries for edits. Keep Unicode separators on the same LSP line.
- [ ] Rerun both tests against language-neutral vectors with escaped newlines. Require exact round trips at every valid boundary. Check that the test fails if the reported start at byte 740 uses byte column 31 in place of UTF-16 column 29. Commit the index and vectors.

### Task 03 — Keep every byte of both languages

**Needs** — 01. **Files** — `crates/core/src/{tokens,diagnostic,rattle_lexer,antt_lexer}.rs` and `crates/core/tests/tokens.rs`.

- [ ] Add `lossless_tokens` and `damaged_suffix`. Require adjacent leaf spans from zero through EOF and byte-identical reconstruction for both inputs, empty and trivia-only files, trailing tabs and a final comment without newline.
- [ ] Run `cargo test -p rattle-tools-core --test tokens` and confirm the missing lexer behavior.
- [ ] Define shared `Limits` and file-local diagnostics with stable code, severity, byte span, message and cause. Attach file identity when collecting diagnostics for a pair in task 08.
- [ ] Implement `lex(kind: Language, text: &str, limits: Limits) -> Lexed` with flat token and trivia ranges, zero-width synthetic leaves and diagnostic spans. Provide a mode-aware cursor for the parser to delegate embedded interiors. Preserve escaped names, comments, strings and byte literals. Mark unterminated suffixes rather than dropping bytes.
- [ ] Confirm the reconstruction check fails when the final comment leaf is omitted. Rerun with independent low token and nesting limits. Require bounded refusal with `resource.limit` and no panic during traversal or drop. Commit both lexers.

### Task 04 — Frame signatures, bodies and embedded regions

**Needs** — 03. **Files** — `crates/core/src/{rattle,regions}.rs` and `crates/core/tests/regions.rs`.

- [ ] Add `clause_ownership`. Require `best` and `max` to own the interiors `[358,427)` and `[722,751)` of their respective `ensures` clauses, excluding both braces. Include traits, impls, async functions and the final `pause`.
- [ ] Add `embedded_delimiters` based on [the boundary cases](../../research/iterations.md#drawing-the-language-boundary). Include nested comments, escaped identifiers, braces in strings and byte literals, incomplete byte literals, a name spelled `spec` and legal and illegal multiline starts. Run `cargo test -p rattle-tools-core --test regions` and verify missing or misplaced boundaries.
- [ ] Implement `parse_rattle(text: &str, limits: Limits) -> RattleFile`. Store each item’s name span, body range and embedded regions with owner, kind, original column and line-start context. Let the grammar select AnTT mode. Respect outer Rattle framing when skipping a body. Mark uncertain suffixes as damaged.
- [ ] Rerun both tests. Reconstruct the entire host including guest interiors exactly once. Require no spurious diagnostic on Base. Commit the item and region parser.

### Task 05 — Recover from broken bodies without losing the next item

**Needs** — 04. **Files** — `crates/core/src/body.rs` and `crates/core/tests/recovery.rs`.

- [ ] Add `broken_first_argument` using Break and `bounded_recovery` with an unclosed string, a malformed nested item, missing delimiters and 100,000 nested delimiters. Run `cargo test -p rattle-tools-core --test recovery` and confirm the missing syntax error or lost following item.
- [ ] Implement `check_bodies(text: &str, file: &RattleFile, limits: Limits) -> Vec<Diagnostic>`. Check delimiter structure and missing expressions in supported call lists. Drain a bounded work queue for nested bodies on a whole-file check. Preserve opaque macro payloads. Every recovery step must advance, return to its caller or terminate.
- [ ] Return `syntax.expectedExpression` on the single comma for Break. Distinguish invalid source, unsupported required forms and resource limits. Preserve earlier trustworthy declarations if the suffix is damaged.
- [ ] Rerun the target, including deep input on a bounded-stack thread. Require a correct answer or explicit limit, no hang and no cascades on Break. Commit recovery and negative cases.

### Task 06 — Index public AnTT signatures

**Needs** — 03. **Files** — `crates/core/src/{antt,exports}.rs` and `crates/core/tests/exports.rs`.

- [ ] Add `one_logical_export`, `empty_or_unknown` and `duplicate_candidate`. Assert one public `larger` at the signature, an attached equation, no exports from the three ordinary imports, no private completions and no duplicate completion from another equation.
- [ ] Run `cargo test -p rattle-tools-core --test exports`. Check that the export table or its coverage is missing.
- [ ] Implement `index_spec(text: &str, limits: Limits) -> SpecIndex`. Distinguish imports, visibility, declaration names, signatures, equations and balanced bodies. Preserve a trustworthy header when only an equation is damaged. When an unsupported public forwarding form such as a wildcard might supply the missing member, return unknown. Never infer exports from a directory or a bare module declaration.
- [ ] Rerun Base, Remove and Rename. A fully removed definition gives a complete empty table, a damaged header prevents a definitive absence, and duplicate competing signatures remain ambiguous. Commit the index.

### Task 07 — Locate qualified names and completion positions

**Needs** — 02, 04. **Files** — `crates/core/src/occurrences.rs` and `crates/core/tests/occurrences.rs`.

- [ ] Add `member_sites` and `trailing_dot`. At line 26 require separate spans for `specs` at `[734,739)`, the dot at `[739,740)` and the member at `[740,746)`. Run `cargo test -p rattle-tools-core --test occurrences` and observe the absent site information.
- [ ] Implement `collect_sites(text: &str, file: &RattleFile) -> Vec<Site>` for code inside supported regions. Preserve the owner and distinct qualifier, member and insertion positions. Convert a guest span to a file span exactly once with checked addition.
- [ ] Rerun with Dot, comments, escaped text, strings, repeated spellings outside contracts and Unicode prefixes. Require both Base sites and no spurious matches. A caret after the dot is eligible even when no member token exists. Commit the occurrence collector.

### Task 08 — Deliver the in-memory workflow

**Needs** — 05, 06, 07. **Files** — `crates/core/src/{analysis,query}.rs` and `crates/core/tests/contract.rs`.

- [ ] Add `live_contract` using the two `larger` rows for A in [navigation.csv](../../research/navigation.csv). Require both uses to jump to the signature `[161,167)`. Confirm a jump to the equation `[190,196)` fails the test. Check exact half-open ends, one completion, no jump on qualifier or brace and two findings on Remove. Run `cargo test -p rattle-tools-core --test contract` and confirm the missing queries.
- [ ] Define `PairInput` with one target and two file IDs, each with immutable text or an unavailable reason. Implement `analyze(input: &PairInput, limits: Limits) -> Analysis`. Index declarations before resolving references. Attach the originating file ID to every source diagnostic. Keep diagnostics and coverage per pass. Scope all internal handles to the build that created them.
- [ ] Expose `definition(&self, at: FilePosition) -> Answer<Lookup>` and `complete(&self, at: FilePosition) -> Answer<Vec<Suggestion>>` on `Analysis`. A position carries target, file and byte offset. Answers own their data and include coverage. Distinguish exact, absent, ambiguous, unknown and no applicable site. Offer only public members. Never fabricate a destination for an unresolved name.
- [ ] Rerun every fixture case. Check that Break still navigates, Move updates spans, Rename follows the new name and an unreadable provider yields `scope.unavailable` with no `spec.missingMember`. Rebuild identical text and reject any stale internal handle. Run `cargo tree -p rattle-tools-core -e normal` and verify no external dependencies. Commit the library workflow.

## Host and CLI

### Task 09 — Load exactly two authorized disk inputs

**Needs** — 08. **Files** — `crates/host/Cargo.toml`, `crates/host/src/{lib,pair,disk}.rs` and `crates/host/tests/disk.rs`.

- [ ] Add `authorized_pair` and `outside_root` using a temporary copy. Instrument reads and place decoy build files, a nested SDK, unrelated Rust files and a symlink outside the authorized root. Run `cargo test -p rattle-tools-host --test disk` and observe missing input checks.
- [ ] Implement `PairRoot::open(root: &Path) -> Result<PairRoot, InputError>` and `PairRoot::read(&self) -> PairInput`. Resolve both fixed relative paths inside the authorized root. Check containment before reading. Reject escaping links, cycles, aliases between the inputs, invalid UTF-8 and oversized inputs. Do not follow project-supplied commands.
- [ ] Rerun with a missing spec, an injected permission error and an unreadable caller. Retain the available file for local diagnostics. Require exactly two source reads on Base, zero reads outside the root, no project execution and no writes. Commit pair loading.

### Task 10 — Expose a read-only check with explicit coverage

**Needs** — 09. **Files** — `crates/cli/Cargo.toml`, `crates/cli/src/{main,check,report}.rs`, `crates/cli/tests/check.rs` and `fixtures/m1/check.json`.

- [ ] Add `check_matrix` calling the actual binary from `CARGO_BIN_EXE_rattle-tools`. Compare stdout, stderr, status and before/after input bytes. Run `cargo test -p rattle-tools --test check` and observe the missing command.
- [ ] Implement `rattle-tools check --pair [--workspace DIR] [--json]` and `exit_status(report: &Report) -> u8`. Build one `Report` in `report.rs` from the disk snapshot and its analysis. Use that same report for both output formats and the exit code. Default to the working directory. Reject an absent pair flag or unsupported command explicitly during M1. Never silently fall back to loose-file checks.
- [ ] Emit human-readable output or one deterministic JSON object with `schemaVersion: 1`, `scope: "pair"`, per-pass coverage, input counts and diagnostics sorted by relative path, start, end and code. Include origin, severity, message and empty edits. Put logs on stderr. Document excluded capabilities in both formats.
- [ ] Rerun with Base → 0, Remove → 1, Break → 1, Unavailable → 2, Break plus Unavailable → 2 with both causes. A syntax finding alone can block later passes without changing exit 1. Require byte-identical JSON on two runs and no mutation. Commit the CLI and reviewed snapshot.

### Task 11 — Give open documents ownership of their text

**Needs** — 09. **Files** — `crates/host/src/{session,snapshot}.rs` and `crates/host/tests/overlays.rs`.

- [ ] Add `unsaved_provider`, `close_before_watcher` and `separate_windows`. Open the same paths in two sessions with different provider text. Run `cargo test -p rattle-tools-host --test overlays` and observe the missing overlay.
- [ ] Create one session per authorized root per window with `Session::new(root: PairRoot) -> Session`. Implement `Session::apply(&mut self, event: Event) -> Result<Snapshot, InputError>` for Open, Change, Close and disk refresh. A snapshot holds immutable `PairInput` and a revision stamp. Apply full-text events in order. Never let a disk refresh replace an open buffer. On close, discard the buffer and reread disk, including deletion and replacement.
- [ ] Run Base → Remove → undo → Remove → close. Compare queries, coverage and diagnostics after every step with `analyze` on an independently assembled pair. Hold the caller version fixed. Test a disk edit and deletion while the provider remains open. While the provider is closed, restore it on disk and refresh. Require the jump to reappear without editing the caller. Require the second session to remain independent.
- [ ] Rerun and verify a simultaneous fresh disk read still returns Base during an unsaved deletion on unchanged disk. Commit the live snapshot owner.

### Task 12 — Prevent obsolete work from publishing

**Needs** — 11. **Files** — `crates/host/src/{revision,scheduler}.rs` and `crates/host/tests/freshness.rs`.

- [ ] Add `late_provider_result`, `reopened_version_one` and `cancelled_request`. Use barriers to finish an old result after undo and after close/reopen at version 1. Run `cargo test -p rattle-tools-host --test freshness` and expose stale acceptance without relying on sleeps.
- [ ] Implement `Session::is_current(&self, stamp: &Stamp) -> bool`. Include session identity, target generation and both files’ content revisions, open generations and current versions. Keep display locations independent of export identity. Reject out-of-order changes and allow a newer version to reuse unchanged text.
- [ ] Serialize changes and the final publication decision. Give workers immutable snapshots and cancellation tokens. Coalesce only background work after applying every notification. Recompute the pair conservatively. Never replay old cursor coordinates on new text.
- [ ] Rerun with reversed completion order, Move, no-op text changes, cancellation and a different session with matching versions. Require zero obsolete publications and agreement with fresh analysis. Commit scheduling and the deterministic race tests.

## Language server

### Task 13 — Establish the typed stdio session

**Needs** — 10, 12. **Files** — `crates/cli/src/{main,lsp}.rs`, `crates/cli/src/lsp/{transport,sync}.rs`, `crates/cli/tests/{handshake.rs,support/mod.rs}` and `crates/cli/Cargo.toml`.

- [ ] Add `stdio_lifecycle`. Launch `rattle-tools lsp --pair` as a child. Send framed initialize, initialized, didOpen, didChange, didClose, shutdown and exit messages. Run `cargo test -p rattle-tools --test handshake` and observe the unsupported entry point.
- [ ] Trial the [Ruff workspace’s typed transport](https://github.com/astral-sh/ruff/blob/01397a117be1973821743ecb44715606de277111/Cargo.toml#L158-L159) with `lsp-server` 0.10 and `gen-lsp-types` 0.11. Confine JSON serialization to the executable. Verify their APIs against the selected toolchain, lock compatible versions and record the choice. Give the ordered session loop a message transport and a worker queue as arguments. Run the same loop over stdio in production and in-memory channels in task 15. Handle a single explicit file workspace via workspace folders or root URI. Explain missing, multiple or unauthorized roots without probing arbitrary files.
- [ ] Report the server name and version in initialize. Negotiate UTF-16 and full sync for the two files. Register only implemented methods. Accept document updates only for the two authorized file URIs. Ignore other documents without reading them, including `.core.antt` and ordinary Rust files. Reject malformed requests without corrupting subsequent frames. Keep logs on stderr.
- [ ] Rerun with fragmented input, paths containing spaces, both opening orders, an unrelated file, an unsupported request and normal shutdown. Check byte-accurate Content-Length, one response per request, full sync and exit 0. Commit transport and the reusable child-process test client.

### Task 14 — Serve navigation, completion and current diagnostics

**Needs** — 13. **Files** — `crates/cli/src/lsp/{queries,diagnostics}.rs`, `crates/cli/src/lsp.rs` and `crates/cli/tests/queries.rs`.

- [ ] Add `contract_over_stdio` and `unsaved_diagnostics`. Run `cargo test -p rattle-tools --test queries` and observe the missing provider capabilities or responses.
- [ ] Advertise definition and completion with a dot trigger. Convert positions using the source from the request snapshot. At (25, 29) require a spec location at (7, 11) through (7, 17) on Base and one `larger` suggestion on Dot. On Dot return one plain text edit inserting `larger` at the empty range (25, 29)–(25, 29). Never return the defining equation or a stale destination.
- [ ] Push versioned diagnostics through one publisher. On Remove send exactly the caller ranges (15, 29)–(15, 35) and (25, 29)–(25, 35). On undo or close send an empty array for the restored caller. Clear closed-file diagnostics. Refresh closed inputs on file notifications and recheck them before the next request when notifications are unavailable. For a missing provider send one visible `window/showMessage` warning when coverage becomes incomplete and return no guessed definitions. Suppress repeat alerts until recovery. Confirm a subsequent successful refresh restores navigation.
- [ ] Observe cancellation and freshness just before sending. Respond to canceled and superseded requests with `RequestCancelled` and `ContentModified` respectively. Suppress stale notifications. Rerun both tests and verify no advertised write, formatting, rename or project reference action. Commit the handlers.

### Task 15 — Replay the complete workflow and delayed edit

**Needs** — 14. **Files** — `fixtures/m1/session.jsonl`, `crates/cli/tests/workflow.rs`, `crates/cli/src/lsp/tests.rs`, `crates/cli/examples/delay_proxy.rs` and `docs/testing/m1-editors.md`.

- [ ] Write `pair_transcript` with named input mutations, request positions, expected spans, exact notification sets and exit statuses. Compare against hand-reviewed data, including [the CSV](../../research/navigation.csv), before generating any snapshots. Run `cargo test -p rattle-tools --test workflow` and confirm the missing transcript runner.
- [ ] Replay Base → Dot → restore → Remove → undo → Remove → close → reopen. Also replay Move, Break, Rename and Unavailable. Compare each final state to fresh library analysis. Run the disk CLI during Remove, then run it on a temporary copy containing identical edited bytes. Expect 0 and 1 respectively. Normalize paths and positions, retaining scope, codes, severity and coverage.
- [ ] In the binary’s test module, add `out_of_order_replies` using the in-memory transport. Hold the worker result for Remove, process undo and publish the restored state, then deliver the held result. Repeat across cancellation and close/reopen at version 1. Run `cargo test -p rattle-tools --bin rattle-tools out_of_order_replies`. Require one terminal response per request, zero stale diagnostics and the correct final state. Use bounded timeouts only to detect hangs.
- [ ] Build a test-only stdio proxy with `cargo build --locked -p rattle-tools --example delay_proxy`. Let it forward notifications while holding a completed suggestion response. Release it after the next caller change. Also provide a pass-through mode for a positive control and an `--omit-completion` mode that removes the advertised completion capability for the startup test. Preserve the request ID and forward any cancellation. Keep the proxy, control channel and test hooks out of the shipped binary.
- [ ] Rerun workflow and workspace tests. Record a reproducible procedure, including how to select the proxy with the trusted server path, demonstrate a held response and verify the buffer byte for byte. Commit the transcript, harness and editor runbook.

## Local editors

Use the same [acceptance sequence](../../plan.md#live-contract-navigation-in-milestone-1) and `docs/testing/m1-editors.md` from task 15 for each adapter. Build `cargo build --release --locked -p rattle-tools` and use the absolute path to the trusted binary outside the opened project. Work on a temporary copy of `fixtures/m1/a` with auto-save disabled. Install development dependencies in advance. Disconnect the network during the workflow.

For each run, capture client build, host, adapter revision, binary identity, loading method and evidence for the following checks. A skipped check remains unverified.

1. Open each language first in a fresh session. Observe coloring, two open documents, one server process and the same result in both orders. An ordinary Rust file must remain with its existing handler.
2. Run Base, Dot, Remove, undo, close and Break. Check selections and diagnostic clearing in the UI. With the spec changed and unsaved, restart the server and verify the overlays are replayed. Keep a second window on the disk version.
3. First accept the prompt response on Dot and verify that it inserts exactly `larger` before the brace. Undo the insertion. With the proxy delaying that request, type `other` before releasing the old response. Check that the obsolete suggestion cannot be accepted and the buffer still contains `specs.other}`. Compare the full buffer to the expected bytes.
4. Configure a missing binary, then an incompatible test server that lacks completion. Expect coloring and actionable setup guidance in both cases. Reject a repository-supplied executable override. Restore the binary and repeat the jump.

### Task 16 — Connect VS Code

**Needs** — 15. **Files** — Under `editors/vscode/` create `package.json`, `package-lock.json`, `tsconfig.json`, `src/extension.ts`, `syntaxes/{rattle,antt}.tmLanguage.json`, `src/test/pair.test.ts` and `README.md`.

- [ ] Define `npm test` for the extension host. Add `oneClientForBothLanguages` and `trustedExecutableOnly`. Confirm a fresh development profile initially lacks the paired client.
- [ ] Associate `.rt` and surface `.antt` with distinct language IDs and TextMate coloring. Test exclusion of `.core.antt` from the client. Review upstream AnTT grammar generation and notices. Register one TypeScript language client with two selectors per workspace and launch `lsp --pair` from a user-controlled absolute path. Provide restart and setup messages.
- [ ] From `editors/vscode` run `npm ci && npm test`. In a clean Extension Development Host run all four checks above. Record the session and delayed completion outcome in the evidence format below. Commit the adapter with its lockfile and loading instructions.

### Task 17 — Connect IntelliJ IDEA

**Needs** — 15. **Files** — Under `editors/intellij/` create the Gradle wrapper, `settings.gradle.kts`, `build.gradle.kts`, `src/main/resources/META-INF/plugin.xml`, `src/main/kotlin/{FileTypes,PairServer,Settings}.kt`, `src/test/kotlin/PairServerTest.kt` and `README.md`.

- [ ] Target unified IntelliJ IDEA 2026.1.4+ with the LSP module. Add `sameDescriptorForBothFiles` and `rustFileUnaffected`. Run `./gradlew test` in the plugin directory and establish the missing associations.
- [ ] Implement Kotlin file types, basic highlighting, an application-level trusted binary setting and one native LSP descriptor per project covering both files. Forward full-text changes, including unsaved edits. Keep semantic logic in the server.
- [ ] Run `./gradlew test` and `./gradlew runIde`. In the sandbox IDE run all four shared checks, including restart with unsaved text. Record evidence or identify the exact unsupported operation. Commit the plugin and sandbox recipe.

### Task 18 — Connect Zed

**Needs** — 15. **Files** — Under `editors/zed/` create `extension.toml`, `Cargo.toml`, `src/lib.rs`, `README.md`, `tests/regions.txt` and any locally owned `languages/{rattle,antt}/{config.toml,highlights.scm}` and `languages/rattle/injections.scm`. Keep the Wasm build independent from the host workspace.

- [ ] In a clean profile test the two language definitions and a single multi-language adapter. Record missing definitions, incompatible grammar ABI or failure to share documents before changing the adapter.
- [ ] Evaluate the [pinned grammar candidates](../../plan.md#editor-contracts-and-distribution). Check rights, notices, generated files, ABI 15 support for AnTT and query compatibility. For the upstream AnTT candidate prepare Node, a C compiler and Tree-sitter CLI 0.25 or newer. Use compatible installed definitions if available, otherwise stage local grammars. Test the actual injection span excluding braces, including byte literals and nested comments.
- [ ] Implement one Rust/Wasm launcher resolving the trusted binary outside the project. Bind it to both language names. Document the exact grammar revisions and development installation steps. No automatic server download.
- [ ] Run `tree-sitter generate` where generated sources are absent, then `tree-sitter test` in each staged grammar source. Verify the capture ranges against `tests/regions.txt` in Zed. Install the development extension in Zed, run all four shared checks and record server identity for both files. Keep any split-session failure open. Commit the launcher and reproducible installation notes.

## Measurements and sign-off

### Task 19 — Establish the first performance baseline

**Needs** — 15. **Files** — `crates/cli/examples/measure_pair.rs`, `crates/cli/tests/measurements.rs` and `docs/testing/m1-measurements.md`.

- [ ] Add `reject_stale_samples` and `nearest_rank_p95`. A response for the wrong revision or span is a failure even if fast. For sorted durations 1 through 100 ms require p95 = 95 ms. Run `cargo test -p rattle-tools --test measurements` and observe the missing validator.
- [ ] Implement the release harness with separate library and stdio measurements. Use a fresh process for cold launch to first correct jump. Warm up each workload explicitly. Collect at least 100 valid observations per warm workload per trial. Bound attempts and fail an incomplete run. Count canceled, missing, stale and incorrect answers separately.
- [ ] Measure definition on Base, completion on Dot, Break to syntax diagnostics, Remove to unchanged-caller diagnostics and undo to clearing. Include serialization, queues and debounce in stdio time. Record files read, bodies visited, peak memory and retained memory after 100 open/close cycles. Report the memory measurement method.
- [ ] Rerun the tests. On the fixed Apple Silicon host, build once and run the measurement command twice per trial for three trials. Store each run separately with hardware, OS, toolchain, revision, fixture hashes and raw samples. Use the same binary for the initial pairs to estimate noise. On later changes alternate baseline and candidate order. Flag reproducible regressions above 10% and evaluate the [proposed budgets](../../plan.md#how-to-decide-whether-it-works) on the separate three-crate workload in M2. Commit the harness and baseline report.

```sh
cargo build --release --locked -p rattle-tools --bin rattle-tools --example measure_pair
target/release/examples/measure_pair --root fixtures/m1/a --server target/release/rattle-tools --samples 100 --cycles 100
```

### Task 20 — Qualify the common foundation

**Needs** — 16, 17, 18, 19. **Files** — Create `docs/testing/m1-results.md`. Update `README.md` and the milestone status in `docs/plan.md` only when supported by evidence.

- [ ] Pin the integrated product commit, build identities, configuration, policy and fixture versions for qualification. Prepare a results table with one row per client and columns for OS/build, adapter and binary revisions, grammar source, offline launch, session count, navigation, completion, diagnostics, recovery, delayed edit, restart, failure behavior and evidence link. Mark omissions untested. Confirm a deliberately missing result prevents sign-off.
- [ ] Run the commands below from a clean checkout after preparing dependencies. Confirm every named test target ran, the CLI reports the pair scope with exit 0 and the core dependency tree contains no host packages. Repeat the CLI with the Remove, Break and Unavailable copies from task 10. Preserve the observed exit statuses.
- [ ] Repeat the shared offline checks on the pinned product revision in all three editors on macOS arm64. Repeat the task 19 measurements if they cover an earlier revision. Attach the transcript, test summaries, client evidence, measurements and unresolved limitations. Confirm no source mutation and no unapproved tool execution.
- [ ] Mark M1 complete only when all required functional cases pass, no stale result or unsafe edit survives, all three client rows are evidenced and the baseline is recorded. Keep missing or failed cells open with reproduction steps. Distinguish provisional latency targets from correctness failures. Commit only evidence and status in a separately reviewed documentation change linking to the tested product commit. Verify that diff and requalify if any product, test, configuration or policy input changes.

```sh
cargo fmt --all -- --check
cargo test --workspace --locked --offline
cargo test --workspace --release --locked --offline
cargo tree -p rattle-tools-core -e normal --locked --offline
cargo build --release --locked --offline -p rattle-tools
target/release/rattle-tools check --pair --workspace fixtures/m1/a --json
```

**Handoff to milestone 2.** Retain this pair, transcript and small-workload baseline. Replace the explicit binding with literal project discovery, then run the [full twelve navigation cases and eight/nine reference expectations](../../plan.md#how-to-decide-whether-it-works) across A, B and C and the separate imports fixture. A passing M1 leaves the nine public preview cells to be tested with release artifacts.
