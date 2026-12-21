# Rattle Tools

An independent developer toolchain for [Rattle and AnTT](https://github.com/anthropics/rattle), starting with a shared Rust engine, a command-line interface, and editor support for VS Code, IntelliJ IDEA, and Zed.

**Status — engineering pilot.** The [M0 checks](docs/factory/README.md) run locally. The [Rust core](crates/core/src/text.rs) has checked byte spans and the [first two fixture files](fixtures/m1/a). The editor plugins are still planned. There is no release to install.

## The first workflow

Open a Rattle project without installing the compiler, Bazel, or AnTT. Follow [`specs.larger` in a Rattle contract](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/tests/programs/separate/a/src/lib.rt#L25-L28) to [its AnTT definition](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/tests/programs/separate/a/specs/Lib.antt#L8-L9). Edit the specification and see completion and diagnostics update in the caller before saving.

The same analysis should power editor navigation, linting, formatting, and CI checks. Formal verification will be a separate, optional integration.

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
