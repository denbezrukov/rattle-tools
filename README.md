# Rattle Tools

Rattle Tools connects a [Rattle](https://github.com/anthropics/rattle)
contract to its AnTT specification. The command line and three development
plugins share a Rust engine. This pilot checks the structure of one explicit
pair of files and resolves qualified references to local specification
members. It does no project discovery, type checking or proof verification.

**M1 remains open.** There is no public release. The
[editor results](docs/testing/m1-results.md) cover Linux x86-64.
The required macOS arm64 editor trials and timing baseline are still pending.

## Check the sample

This example was tested on Linux x86-64. Pair loading requires Unix.
Use [Rust 1.100.1](rust-toolchain.toml) and a native linker. From the
repository root, run `cargo fetch --locked` while connected to stage
the dependencies. Then disconnect and run

```sh
cargo run --quiet --locked --offline --release -p rattle-tools --bin rattle-tools -- \
    check --pair --workspace fixtures/m1/a --json
```

For the original [pair](fixtures/m1/a), expect exit code 0 and JSON
with `"scope": "pair"` and `"diagnostics": []`. The command reads from disk.
It cannot see unsaved changes in an editor.

## Try an editor

Start with VS Code on Linux. Follow the setup guide for your editor.
Use a fresh profile, a disposable copy of the sample and a matching
server built from the same checkout. Keep Auto Save off.

| Setup guide | What the Linux trials showed |
| --- | --- |
| [VS Code](editors/vscode/README.md) | Navigation, completion and live diagnostics worked. Use the [corrected extension](https://github.com/denbezrukov/rattle-tools/pull/24) in an empty extensions directory. Discard the earlier VSIX from `d7eb458`. Both display `0.1.0`. |
| [Zed](editors/zed/README.md) | Use a new private profile only with the sample. A trusted project can bypass the [launch check](docs/testing/m1-results.md#zed-launch-settings). For a [startup warning](editors/zed/README.md#check-a-startup-warning), restore the matching server and restart. |
| [IntelliJ IDEA](editors/intellij/README.md) | The [Kotlin adapter](docs/testing/m1-results.md#intellij-completion) now limits completion to the current Rattle caller in JVM tests. The native build, installation and editor UI remain unverified. |

**In Zed, [refresh the list](editors/zed/README.md#refresh-an-open-suggestion)
after editing either file or restarting the server.** A visible suggestion
can still insert the old name. In a new trial profile, press Ctrl+Space
and wait for a fresh match. In older profiles, press Escape first.
If the list stays closed, Enter can add a newline. After a restart,
wait for both files to reopen and retry the jump. A check mark can appear
[before the errors return](docs/testing/m1-results.md#when-errors-disappear-during-a-zed-restart).

On line 26 of [the caller](fixtures/m1/a/src/lib.rt#L26), use **Go to Definition**
on `larger`. The target is the declaration on line 8 of
[the specification](fixtures/m1/a/specs/Lib.antt#L8).
In your copy, delete lines 8 and 9 of the specification without saving.
Look for two errors on caller lines 16 and 26. Undo to clear them.
The [editor test procedure](docs/testing/m1-editors.md) covers completion,
discard, restart and delayed replies.

## Project plan

- [Milestone 0 operator runbook](docs/factory/README.md), [implementation tasks](docs/superpowers/plans/2026-12-20-factory-pilot.md), [local test results](docs/factory/m0-results.md) and [100 review passes](docs/research/factory-review.md)
- [Milestone 1 implementation tasks](docs/superpowers/plans/2026-12-20-live-contract-navigation.md) and [the two-file acceptance test](docs/plan.md#live-contract-navigation-in-milestone-1)
- [Editor design](docs/superpowers/specs/2026-12-21-editor-delivery-design.md), [client verification plan](docs/superpowers/plans/2026-12-21-editor-delivery.md) and [100 review questions](docs/research/editor-review.md)
- [Research findings](docs/research/README.md), [100 investigations](docs/research/iterations.md) and [navigation fixtures](docs/research/navigation.csv)
- [Scope](docs/plan.md#decisions-and-scope) and [proposed commands](docs/plan.md#proposed-command-line)
- [Parser, semantic analysis, and workspace model](docs/plan.md#architecture)
- [VS Code, IntelliJ IDEA, and Zed](docs/plan.md#editor-contracts-and-distribution)
- [Migration from Rust to Rattle](docs/plan.md#moving-the-implementation-to-rattle)
- [Milestones and acceptance criteria](docs/plan.md#how-to-decide-whether-it-works)

This is a community project, independent of Anthropic.
