# Three-editor qualification implementation plan

> **For agentic workers** — Use `superpowers:executing-plans` for each granted task. Steps use checkbox syntax for tracking. Keep the existing task numbers and the single implementer.

**Goal** — Demonstrate one unsaved cross-language workflow in VS Code, IntelliJ IDEA and Zed, with enough evidence to tell a stale result from a correct one.

**Architecture** — A test-only proxy observes the same stdio server as the production clients. Each adapter exercises the editor's native features. The final report joins client observations with request IDs, full texts, disk hashes and process identity.

**Tech stack** — Rust, JSON-RPC over stdio, TypeScript, Kotlin, Rust/Wasm and Tree-sitter.

**Spec** — [Editor design](../specs/2026-12-21-editor-delivery-design.md), [original M1 implementation plan](2026-12-20-live-contract-navigation.md) and [fixture contract](2026-12-20-live-contract-navigation.md#fixture-contract).

## Global constraints

- This proposal expands the verification steps of existing tasks. It does not replace the 20-task plan, grant work or change policy. Use [M0](../../factory/README.md) with one active product claim, separate review for protected files, an independent reviewer and human approval of each current change before merge. Confirm any additional test expectation or file in the task record before implementation.
- Complete 01–14 in dependency order. Task 15 needs 14. Tasks 16–19 each need integrated 15. Task 20 needs all of 16–19. Start the next assignment from the actual integrated base. Repeat checks after a changed base.
- Run M1 on macOS arm64 with a local copy of `fixtures/m1/a`, auto-save disabled, no network, compiler, Bazel or AnTT. Prepare tools and dependencies beforehand. Use a user-controlled server outside the workspace. Do not execute project files or fetch binaries at launch.
- Preserve full-text sync, zero-based UTF-16 wire coordinates and half-open UTF-8 bytes internally. Record LF fixture bytes independently of UI text. Treat CRLF trials as separate cases.
- A missing test tool, zero tests or an unavailable host leaves a case unverified. Keep all test controls outside the distributed executable. Redact unrelated local paths, settings and environment values.

## Review focus

| Risk | Fault to inject | Owner |
|---|---|---|
| A delay ends after one keystroke | Send partial prefixes before the release text | 15 |
| Completion filtering conceals a stale edit | Use a matching prefix and change only the provider in a second trial | 15–18 |
| Workspace trust is disabled by the test launcher | Repeat the override trial with native trust enabled | 16 |
| Closing a tab preserves the dirty provider | Verify the actual close, disk state and next jump | 17 |
| A correct scanner feeds braces to the guest language | Compare both injected ranges with the fixture bytes | 18 |

## Evidence shared by tasks 15–20

Task 15 owns `fixtures/m1/session.jsonl`, `crates/cli/tests/workflow.rs`, `crates/cli/src/lsp/tests.rs`, `crates/cli/examples/delay_proxy.rs` and `docs/testing/m1-editors.md`. The three adapters consume the documented proxy interface. For a test run select the proxy as the trusted server path. Configure it through a private file beside that test executable, never from the working directory. Include the absolute backend path, mode and expected fixture state. Keep the example's relay callable as a test-only Rust module from the workflow test. Task 19 owns the measurement harness and task 20 owns the qualification report. Retain the original file lists and all original tests.

Build the trusted server and test proxy on the integrated revision once they exist.

```sh
cargo build --release --locked -p rattle-tools --bin rattle-tools
cargo build --locked -p rattle-tools --example delay_proxy
```

For each trial record client build, OS, profile, product and adapter revisions, tool identities, launch mode, worktree identity, server PID and session. On a private trace channel outside the project capture ordered requests, responses, cancellations, notifications, document versions and the two fixture texts or their hashes. Distinguish client-to-proxy receipt, forwarding to the server, server reply and delivery to the client. Never log to protocol stdout.

Start from the reviewed LF bytes each time. Delete caller `[740,751)` for Dot. Check the complete caller against an independently constructed expectation. The following SHA-256 values refer to the **whole file**, including the final newline.

| Trial | Expected ending of clause | Bytes | SHA-256 |
|---|---|---:|---|
| Dot or provider-only hold | `specs.}` | 1,312 | `bb35f5cfd451e2026389514f22c2ac05917085aa0045468be1842cbaf4955303` |
| Current response accepted | `specs.larger}` | 1,318 | `ac21036c6e423fb9c5daec0a9a4d706e3743f5d1e602942d6d627395a7f11767` |
| Nonmatching input | `specs.other}` | 1,317 | `3857a3d09950bac80c261079c3ba47e9c4f398ec701b6a6e058ac03e479f05b9` |
| Matching input | `specs.larg}` | 1,316 | `2054c744adeb61179881bdfe6e5d7902868bcb86aeb66e899b89b23b5fa77ff3` |

### Task 15 — Prove both sides of the wire

- [ ] In `workflow.rs` add `release_after_full_change`. Exercise the same relay logic as the example using in-memory streams. Hold a completed Dot response, then send caller change `o`. Inject an unrelated server reply and a client cancellation for the held ID. Assert the reply reached the client and the cancellation reached the server **before sending** `ot`. The original response must still be held. Send `ot` and then `other`. Require exactly one delivery of the held ID after the final change. A blocked relay fails even if the final text matches. Repeat with a single coalesced change and a string request ID.
- [ ] Run `cargo test --locked -p rattle-tools --test workflow`. Establish the missing behavior. Verify that changing the release rule to the first change fails the prefix case.
- [ ] Keep `out_of_order_replies` in the binary's test module. Hold a **worker** before publication across undo, cancellation and close/reopen at version 1. Require one terminal response per request, no obsolete diagnostics and correct final results. Record already-sent notifications separately.
- [ ] Implement the example as a transparent framed relay. Use a trusted operator launch configuration outside the workspace for the binary and test mode. Keep the client's `lsp --pair` arguments intact. Support pass-through, `--omit-completion` and holding the first successful Dot response containing the expected insertion. Key it by connection and typed request ID. In completion mode forward all notifications, cancellation and unrelated traffic immediately. Never synthesize a replacement response.
- [ ] In hold mode wait for a full `didChange` with the expected URI, open generation, a newer version and exact target text. In a separate provider-only run wait for provider Remove `[150,222)` while the caller remains Dot. Confirm the full change was forwarded, record the release signal and deliver the held response once. Fail a missing hold, timeout or lost session. Never replay a held frame into a new connection.
- [ ] Add `ordered_diagnostic_delivery` to `workflow.rs`. In a separate diagnostic mode buffer the server stream starting with the two caller errors for Remove. Keep client traffic flowing. Forward the provider undo before releasing any buffered messages. Require the caller clear to arrive from the server. Drain errors, intervening frames and the clear to the client in original order. Test that an early clear, missing error pair or timeout fails. Keep the trial free of unrelated requests and bound the queue.
- [ ] Rerun the workflow target, `cargo test --locked -p rattle-tools --bin rattle-tools out_of_order_replies` and `cargo test --workspace --locked`. Check nonzero named results. Document the controls and commit the harness and procedure with task 15.

### Shared run for tasks 16, 17 and 18

- [ ] Run all [four editor checks](2026-12-20-live-contract-navigation.md#local-editors) in fresh profiles, including both opening orders. Record exactly one server per session, distinct sessions on the same path, both live texts and unchanged disk. Check the actual selection and the two error ranges in the UI.
- [ ] Accept the prompt suggestion on Dot. Undo. In separate trials hold the completed response before typing `other`, typing `larg` or changing the provider only. Require a held ID in each case. Record trigger versus manual completion, focus changes, cancellation, release and new requests. A test in which no old result reaches the client cannot prove stale-result handling.
- [ ] Attempt to accept the old suggestion if exposed. Require that it cannot apply. On a rejected acceptance, require the caller text to remain identical throughout, including the typed prefix. Inspect every local edit. A deletion followed by restoration still fails. A new valid response for a matching prefix may legitimately offer `larger`. Attribute it by ID and leave it unaccepted for the hash check. If attribution is impossible, record an inconclusive trial. After provider Remove require no `larger` in a fresh request. If the editor needs a focus change to edit the provider, record whether that closed the completion list before delivery. A canceled popup alone cannot prove rejection of a still-visible stale item.
- [ ] In a separate pass-through run let the correct suggestion reach the client. Keep focus in the caller and change only the provider. Record how the editor identifies the original item and when it was offered. An optional resolve request is useful evidence of timing. Confirm visibility separately. Run the following checks separately with the same initial suggestion.
  - [ ] Attempt acceptance immediately after the local edit, before requesting a flush or waiting for the server. Record local Remove, the accept command, any caller edit, transmission of Remove and receipt at the server in order. If the client queues changes, demonstrate an attempt during the pending interval. An unobservable interval leaves the case unverified. For synchronous delivery, show the order instead of assuming a delay.
  - [ ] Attempt acceptance again in a fresh trial after Remove reaches the server. In either trial fail any stale insertion, even a transient one later undone. Repeat without Remove and require a successful current insertion.
- [ ] With pass-through, wait for both Remove errors to be visible. Undo and observe the wire clear and empty UI. Repeat in diagnostic mode. Wait for the proxy to confirm it has buffered both errors before undo. Observe ordered delivery, any transient display and the final UI. A stale reappearance after applying the clear fails. The in-memory worker barrier is used only in task 15.
- [ ] Restore Base and remove the provider definition without saving. Restart the server with the dirty buffer. Trace the first caller result and UI event on the new connection. Trigger navigation during replay, before both current opens arrive. Allow a queued request or temporary refusal. Fail an early stale Base jump or incorrect clear, even if the final errors are correct. Verify both live texts and the two caller errors after replay. Record when the client signals readiness or queues the request relative to each open. If the startup interval or that ordering cannot be observed, mark the case unverified. In a separate caller-only control, start with the provider closed and its original contents on disk. Restart and require the first definition response for `[161,167)` before any provider `didOpen` on the new connection. Following that location may then open the provider. Fail a server that waits indefinitely for a second open. In a fresh session repeat Remove. Require the exact dirty text at the server and both caller diagnostics before genuine discard without undo. Verify `didClose`, unchanged provider bytes and recovery on the next query without waiting for a watcher. Separately discard immediately and record any coalesced updates. Count the recovery case only when the server observed the dirty state.
- [ ] Configure an absent binary, then the trusted proxy with `--omit-completion`. Require actionable setup guidance and coloring for each. Check the workspace override with harmless controlled settings and no executable in the project. Verify the actual path and arguments before normal launch. Record any host bypass as a failure. Restore the trusted setup and jump again.

### Task 16 — VS Code

- [ ] In `editors/vscode/src/test/pair.test.ts` add `oneClientForBothLanguages` and `trustedExecutableOnly`. Require two language IDs, one client, the exact executable and two arguments. Check that ordinary Rust and `.core.antt` are excluded from LSP traffic.
- [ ] Run `npm test` in `editors/vscode` with a preinstalled executable, fresh profile and explicit compiled test entry. Confirm the missing association or incorrect launch first.
- [ ] In `package.json` and `src/extension.ts` declare both activation events, serialize startup and read only the local machine's user setting for the trusted path. Use the executable transport with its default stdio behavior. Keep the two grammars usable when the server is absent.
- [ ] In both file orders, try `.core.antt` and `.CORE.ANTT`. Check the resolved language IDs, open, full change, close and feature requests on the wire. Confirm that legitimate AnTT requests still pass. Verify the effective working directory and arguments with the user binary outside the project.
- [ ] Compare `vscode.open` with `openTextDocument` followed by `showTextDocument`. Revert, close and record `isClosed` and `didClose` separately. Use the first path for a positive lifetime control. Then repeat with genuine discard. A hidden tab cannot establish that the server released its overlay. In the [dirty close trial](../../research/editor-review.md#vs-code-startup-and-close), the next open reused a version. Verify fresh open identity even then. Check for saves of the two test files separately from unrelated profile writes.
- [ ] Compare [decoded text and positions](../../research/editor-review.md#vs-code-text-and-positions) with the actual full-text messages. Test a BOM, mixed line endings, an astral scalar and an interior CRLF offset. Use the live text for protocol positions. Enforce the edit boundary rules even when the editor accepts or clamps an input.
- [ ] In the [delayed suggestion trials](../../research/editor-review.md#vs-code-and-a-delayed-suggestion), compare caller and provider identities, open generations and versions across the wait. Also change the provider after the editor has the item. Trace resolve when present, the actual insertion and the complete final text. Keep a valid unrelated completion selected across the same provider edit. Try it alone and in a mixed list with the obsolete item. Require that it can still be accepted. A global dismissal can mask a failure, even when limited to lists containing a server item. Leave the client unverified if the old insertion cannot be prevented safely.
- [ ] Rerun `npm test` and the shared run. Repeat with workspace trust enabled in both a trusted folder and Restricted Mode, a folder override and a path containing spaces. Capture launch, full changes, cancellation and visible clearing. Commit the adapter, lockfile, tests and instructions together.

### Task 17 — IntelliJ IDEA

- [ ] In `editors/intellij/src/test/kotlin/PairServerTest.kt` add `sameDescriptorForBothFiles` and `rustFileUnaffected`. Compare the project, root and descriptor and require no ordinary Rust registration.
- [ ] From `editors/intellij` run `./gradlew --offline test`. Confirm the missing registration before implementing `FileTypes.kt`, `PairServer.kt`, `Settings.kt` and `plugin.xml` at the paths in the original plan.
- [ ] Register one native provider on unified IDEA 2026.1.4 with the LSP module. Use a project descriptor and application-local executable. Check native full synchronization and capability failure handling using public APIs.
- [ ] Rerun the tests and `./gradlew --offline runIde`. Disable idle and focus-loss saving. Perform the shared run and log dirty tab closure and same-path isolation separately. Check the provider immediately after closing the last tab and again on restart. A hidden dirty buffer may still replay. Keep any silent save or missing close open. Commit the plugin and sandbox recipe with the evidence.

### Task 18 — Zed

- [ ] Before enabling the adapter, inspect the pinned build's scoped binary precedence. Use a path that does not exist and a harmless argument marker. Stop the launch trial if project configuration can select an executable. The [built-in Rust control](../../research/editor-review.md#zed-settings-precedence) already showed this risk on Linux. Keep both paths nonexistent during any repeat. A separately controlled grammar trial may still proceed.
- [ ] In `editors/zed/tests/regions.txt` record the LF fixture, two inner spans and the two whole-block negative controls in the [design](../specs/2026-12-21-editor-delivery-design.md#zed). Verify that a capture including either brace fails the range comparison.
- [ ] Check origin, license, generated inputs, ABI and query support before staging grammars. Run `tree-sitter generate --abi 15` where generation is required and `tree-sitter test` in each staged source. Review a changed tree independently. Verify the actual guest layer in Zed with comments, byte literals, edits and undo.
- [ ] With an approved safe launch path, bind both definitions to one adapter in `editors/zed/extension.toml` and `src/lib.rs`. Use the two native language names and check their protocol IDs. Record the version of each definition and any external provider.
- [ ] Install the development extension in a clean profile. Repeat the shared run and record worktree, PID, both opens, guest ranges and capability failure reporting. A split session or unpreventable override blocks qualification. Commit the launcher and reproducible installation notes only through the reviewed task.

### Tasks 19 and 20 — Preserve evidence across the last merge

- [ ] In `crates/cli/tests/measurements.rs` reject stale or wrong ranges and require nearest-rank p95 of 1 through 100 ms to equal 95 ms. Run `cargo test --locked -p rattle-tools --test measurements` before and after the task 19 harness. Verify that every named control ran.
- [ ] Run the [measurement commands](2026-12-20-live-contract-navigation.md#task-19--establish-the-first-performance-baseline) on the fixed host. Preserve all six runs across three paired trials and the raw failures. Commit `docs/testing/m1-measurements.md` with the harness under task 19.
- [ ] Under task 20, pin the integrated product revision and rerun any stale client trial or measurement. Run the [original sign-off commands](2026-12-20-live-contract-navigation.md#task-20--qualify-the-common-foundation). Verify all exit statuses and that the core still has no host dependencies.
- [ ] In `docs/testing/m1-results.md` remove one result from a disposable report and confirm sign-off fails. Require every original column, a link to the raw evidence, explicit failures and the exact binary identity. Record whether each test used a real editor, proxy or library harness.
- [ ] Commit the evidence report under task 20. Submit protected status changes separately as required by M0. Mark the milestone complete only after the actual integrated results and human review.

## Carry the checks forward

| Next milestone | First reviewable result | Failure that keeps it open |
|---|---|---|
| M2 | Run the three-crate [navigation cases](../../plan.md#how-to-decide-whether-it-works) in the library, protocol and clients. Compare exact forward and reverse sets with and without declarations. | An unopened importer is lost, an alias changes identity unexpectedly, or incomplete coverage appears complete. |
| M3 | Install the actual artifacts in all nine editor and host cells. Retry the shared workflow, safe actions and formatting with delayed application. | One stale edit, missing offline install or unverified cell prevents the public preview. |
| M4 | Run optional compiler checks on saved inputs in a trusted Linux trial. Repeat standalone tests with no compiler. | A historical result looks current, a failed proof looks verified or normal editing starts a project command. |
| M5 | Compare position conversion in two separate executables before moving another component. Test rollback and a downstream Rust consumer. | A behavioral discrepancy, missing host, unmeasured budget or incompatible consumer prevents switching the default. |

Use [rounds 4 and 5](../../research/editor-review.md#round-4--what-breaks-beyond-the-pair) to prepare those task records after their prerequisites are accepted. This plan specifies M1 verification only.
