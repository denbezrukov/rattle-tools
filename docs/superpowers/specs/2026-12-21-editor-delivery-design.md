# Make the same jump in three editors

**Proposal for review · 21 December 2026**

In VS Code, IntelliJ IDEA and Zed, a developer opens `a/src/lib.rt`, jumps from `specs.larger` to its AnTT signature and removes the export without saving. Both caller errors must appear with the caller untouched. Discarding the change must restore the jump. A CLI check on the original files must stay green. The [fixture contract](../plans/2026-12-20-live-contract-navigation.md#fixture-contract) fixes the bytes and positions.

This supplements the [project plan](../../plan.md) and its [20 M1 tasks](../plans/2026-12-20-live-contract-navigation.md). The [test plan](../plans/2026-12-21-editor-delivery.md) gives each check an owner within that sequence. These are recommendations for human review. They grant no product assignment, change no trusted expectation and authorize no merge. Follow the [M0 handoff](../../factory/README.md) for each change, including independent review and human approval of the current commit. Review any change to expected behavior or policy separately.

## Keep the semantics in one place

Use the existing design of a portable Rust library, a host for files and snapshots, and one stdio server per workspace session. Both languages must reach the same server. Separate servers for Rattle and AnTT would need a way to exchange unsaved text. A daemon shared between windows would need a new isolation and lifetime model. Neither is needed to test this workflow.

- The core reports byte ranges, including the distinction between an unknown export set and a complete set without `larger`. Perform position conversion once, against the text of the relevant file in that snapshot.
- The host tracks the session, open generation, document version and the dependencies behind each answer. A different provider invalidates a caller answer even when its own version is unchanged. At close reread disk before accepting a new result. On restart identify the new process and observe both live buffers before counting a jump.
- The executable owns protocol framing, typed messages and one ordered publisher. Trial `lsp-server` 0.10 and `gen-lsp-types` 0.11 in task 13 as planned. Record the lockfile and cancellation results before choosing them. Use explicit open/close and full changes, UTF-16 and the two pair URIs. M1 advertises no workspace writes.
- The clients own language association, coloring, trusted launch, setup guidance and native presentation. Use one explicit local root, a trusted absolute binary outside it and fixed arguments `lsp --pair`. Check both file orders, other windows, ordinary Rust and `.core.antt`. Distinguish a client that sends an excluded buffer from a server that ignores it.

## What can fool a passing demo

**Delayed results.** A server can drop an old worker result before publication. A second race begins once a correct response is on the wire. The task 15 proxy must hold that completed response by ID. Waiting for the first caller change can release after just `o` of `other`. Wait for the intended full text and version, record cancellation and distinguish the old ID from a new completion. A nonmatching prefix can also hide a stale suggestion. Try a matching prefix and change just the provider while the caller stays on Dot. Record which request supplied the displayed choice and what could actually be applied.

**Discard and restart.** Undo, a save and closing a dirty tab are different events. A close test needs evidence of `didClose`, unchanged disk and recovered results before relying on watchers. A restart needs evidence of fresh `didOpen` texts on a new connection. Session and generation disambiguate reused versions, including zero. A second copy of the directory cannot show that two sessions on the same path are independent.

**Startup.** Test an absent server, an incompatible server, and a workspace attempting to choose the program or change how it runs. Use an inert test double outside the fixture and observe launch decisions without executing project files. Require guidance and coloring on startup failure, and a successful retry. If the editor can bypass the adapter, keep the cell unverified until the host provides a safe route. Restricting the test to a trusted clean project does not cover this case.

### How to score the boundary cases

These proposed interpretations keep evidence comparable across clients. Confirm them in the plan review before relying on them.

1. Qualify an unmodified, identifiable editor build. A patched host can demonstrate a remedy. Record that separately and keep the standard host open until the workflow passes there. Escalate a required fork or upstream change before treating it as a product dependency.
2. Record the last provider update consumed by the server before publishing. Any older work published after that update fails. A message already sent before undo may be on screen until the ordered clear arrives. Record this interval. A late reappearance or stale final display fails. Require the current set in the UI after the wire clear is applied. Use the in-memory barrier only for the worker race. The native trial delays the server stream in order, starting at an already-sent diagnostic pair and ending with the clear.
3. All servers must ignore unrelated URIs before reading, indexing or diagnosing them. Require client-side `.core.antt` exclusion in VS Code. In native clients record any automatic suffix match and transmission explicitly. Do not claim client exclusion for a transmitted file. Treat any unexpected transmission as an open finding for human review, even if server rejection passes. Ordinary Rust must keep its own handler everywhere.

## Client findings

### VS Code

The [activation generator](https://github.com/microsoft/vscode/blob/5333c1dd678257d8b3d71cbd683e0923ad2d3d0d/src/vs/workbench/services/language/common/languageService.ts#L115-L121) checks for a language configuration. Task 16 lists no configuration files. Declare `onLanguage:rattle` and `onLanguage:antt` explicitly. Constrain executable lookup to the local machine's user setting and validate the resolved file. In [the executable branch](https://github.com/microsoft/vscode-languageserver-node/blob/5dc125786ebb9a8349c366a880cd201545efb414/client/src/node/main.ts#L490-L513) specifying stdio adds `--stdio`. Omit the transport field to keep the exact argument vector. Test in a real local extension host with a preinstalled editor. The [default test launcher](https://github.com/microsoft/vscode-test/blob/143e3c2b34ddf53617cc5dbfb61c844c17ebc9d1/lib/runTest.ts#L80-L105) disables workspace trust. Repeat trust cases with trust enabled.

The client has a [change timer](https://github.com/microsoft/vscode-languageserver-node/blob/5dc125786ebb9a8349c366a880cd201545efb414/client/src/common/client.ts#L776-L782) and [does not advertise diagnostic version support](https://github.com/microsoft/vscode-languageserver-node/blob/5dc125786ebb9a8349c366a880cd201545efb414/client/src/common/client.ts#L2151-L2157). Observe the wire and the UI. Do not infer either from a fixed delay. For M3, [conversion of document changes](https://github.com/microsoft/vscode-languageserver-node/blob/5dc125786ebb9a8349c366a880cd201545efb414/client/src/common/protocolConverter.ts#L1143-L1165) can lose the source version. Verify protection at application time, including after a preview.

### IntelliJ IDEA

Target unified IDEA 2026.1.4 with the LSP module. Register one project descriptor covering both files. Verify its actual root and native full-text changes. The [tab listener](https://github.com/JetBrains/intellij-community/blob/456919a9624bae72ac12efafc35d2b916cb0c5c5/platform/lsp-impl/src/impl/platformListeners/LspFileEditorManagerListener.kt#L25-L34) skips dirty documents. The [sync manager](https://github.com/JetBrains/intellij-community/blob/456919a9624bae72ac12efafc35d2b916cb0c5c5/platform/lsp-impl/src/impl/documentSync/LspDocumentSyncManager.kt#L94-L142) checks whether the document is still open or unsaved and can replay unsaved files on restart. Test a genuine discard with auto-save disabled. Leave the close case open if the native path saves, silently keeps the overlay or requires undo first.

Check same-path isolation with separate IDE processes and profiles. Report restrictions on opening the same project twice. For M2 the [native usage search](https://github.com/JetBrains/intellij-community/blob/456919a9624bae72ac12efafc35d2b916cb0c5c5/platform/lsp-impl/src/impl/features/usages/LspUsageSearcher.kt#L43-L62) requests declarations. Expect nine `larger` locations there and verify the eight-location variant separately. For M3, pause after [action availability](https://github.com/JetBrains/intellij-community/blob/456919a9624bae72ac12efafc35d2b916cb0c5c5/platform/lsp/src/api/customization/LspIntentionAction.kt#L227-L267) before applying. A version check before preview cannot establish freshness afterward.

### Zed

Register both languages on one adapter with [`language_ids`](https://github.com/zed-industries/zed/blob/ea378e1a69fad0984c8507b5dfa1f3e126348d6c/crates/extension/src/extension_manifest.rs#L250-L263). Check one worktree, root, server ID and process. In the pinned host, [scoped binary settings](https://github.com/zed-industries/zed/blob/ea378e1a69fad0984c8507b5dfa1f3e126348d6c/crates/project/src/lsp_store.rs#L787-L825) can supply `binary.path` before the launcher runs. Check [arguments and environment](https://github.com/zed-industries/zed/blob/ea378e1a69fad0984c8507b5dfa1f3e126348d6c/crates/project/src/lsp_store.rs#L881-L945) too. A Wasm path check alone cannot establish trust. Restricted Mode disabling the server cannot prove the positive workflow. Also establish how a missing completion capability reaches the user. Both remain open host questions.

Zed [reads the raw node ranges](https://github.com/zed-industries/zed/blob/ea378e1a69fad0984c8507b5dfa1f3e126348d6c/crates/language/src/syntax_map.rs#L1699-L1708) for [included text](https://github.com/zed-industries/zed/blob/ea378e1a69fad0984c8507b5dfa1f3e126348d6c/crates/language/src/syntax_map.rs#L1775-L1783). The [candidate query](https://github.com/IVRZ-da/tree-sitter-rattle/blob/3ca2061cbe8233fb4fdb7d830417c1709bb6400a/queries/injections.scm#L11-L14) asks `#offset!` to trim a token containing the outer braces. On Base the raw captures are `[357,428)` and `[721,752)`. The two contract interiors are `[358,427)` and `[722,751)`. Inspect the guest layer itself.

A disposable grammar experiment put the delimiters in the host and captured a separate interior node. It also corrected how the scanner resumes after an invalid byte literal followed by a dotted name. See the [experiment and limitations](../../research/editor-review.md#grammar-experiment). No grammar is selected or bundled here. Review upstream rights, generated files, changed syntax trees, compiled Wasm and actual Zed injections before adoption.

## What counts as working

M1 requires one integrated revision on macOS arm64, offline with the compiler, Bazel and AnTT absent. A transcript, grammar experiment or mocked host alone cannot qualify a plugin. Preserve the client build, package identity, observed texts, process IDs, evidence and failures for each editor. Mark skipped cases unverified. Keep the [milestone gates](../../plan.md#how-to-decide-whether-it-works).

M2 repeats navigation with target discovery and reverse references. M3 repeats installation, live editing, lint and formatting with the actual preview artifacts on macOS arm64, Linux x86-64 and Windows x86-64. All nine cells must pass for the public preview. M4 adds optional trusted Linux checks on saved inputs. M5 compares separate Rust and Rattle implementations and retains rollback. Neither changes the requirement that ordinary editor use works offline.
