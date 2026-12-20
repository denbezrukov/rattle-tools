# What to build first in Rattle Tools

**Make a contract trustworthy to navigate while its specification is changing.** A developer should be able to follow `specs.larger` into AnTT, change the public definition without saving, and immediately see which Rattle callers and downstream imports need attention. This should work offline with no compiler or Bazel. That one task exercises the hardest shared behavior needed by editors and CI.

This is a research recommendation for the [existing plan](../plan.md), based on [100 source investigations](iterations.md). The repository was at the planning stage on 20 December 2026. The measurements below concern source files and a small graph model. The product, its performance and all nine editor/host combinations remain untested.

## The first demonstration

Use the real [caller in A](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/tests/programs/separate/a/src/lib.rt#L15-L29) and [its public specification](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/tests/programs/separate/a/specs/Lib.antt#L4-L9). Supply A’s membership explicitly in the first test. Keep disk contents unchanged throughout.

| Action | Required observation |
|---|---|
| Open both files and select `larger` on A line 26 | Jump from UTF-8 bytes [740, 746) to [161, 167) in the specification, the signature on line 8. The caller’s zero-based LSP position is (25, 29). |
| Temporarily leave just `specs.` before the brace | Completion offers `larger`. Restore the expression before the next step. |
| Remove both the signature and its equation in the unsaved specification | With a complete local export table, the two uses on lines 16 and 26 report a missing member. Completion drops it. The disk-based CLI still sees the original. |
| Undo, then repeat the removal and close without saving | Each restoration brings the jump and completion back and clears the old diagnostics. No watcher event is needed. |
| Delay the removal analysis until after undo | Discard the late result even though the caller version has stayed the same. A reopened document with a reused version must also reject it. |
| Break a balanced expression in `best` | Report a local syntax error, retain navigation to the following `max` and withhold automatic edits. |

Also try an unreadable provider. A missing input makes the answer **unknown**. A complete export table that lacks the name makes it **missing**. This distinction determines whether CI reports incomplete work (2) or a known error (1). When a syntax error alone blocks later passes, the [plan’s syntax rule](../plan.md#proposed-command-line) still applies.

## The next test exposes the project model

```text
A  specs/Lib.antt   declares larger ──→ A contracts
          │
          └──→ B  specs/Lib.antt   publicly forwards larger
                          ├──→ B ghost member
                          ├──→ B proof import and use
                          └──→ C spec import and use
```

Arrows show how a change travels. C depends on B and std. It has no direct dependency on A. Removing only B’s public forwarding must leave A’s own jumps intact. Removing A’s definition should identify the two direct contract failures and the broken forwarding site, then explain blocked downstream results without duplicating the root error.

The [ten source locations](../plan.md#how-to-decide-whether-it-works) give **eight references** across the selected project, including unopened files. Five are uses, two are imports and one is a re-export. Including the primary declaration gives nine. The equation belongs to that declaration. When required files are unavailable, preserve any exact individual jump and report why a complete reference search cannot be delivered.

For the next ambiguity test, use [the imports fixture](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/tests/prover/imports/src/lib.rt#L55-L75). `bound` and the unshadowed `limit` lead to the same origin. The contract inside `same` refers to its parameter. I recommend that Find Usages on an explicit alias show that binding’s uses, while Go to Definition follows its origin. Keep this policy open for review. The unaliased B re-export still participates in A’s reverse query.

## What the comparison changes

| Source | Decision for this project |
|---|---|
| [Rattle and AnTT](iterations.md#drawing-the-language-boundary) | Follow the reference grammar’s separation of headers, bodies and embedded text. Upstream AnTT already supplies a server and Rust analysis APIs. Compare against them on supported standalone examples. Own the live Rattle context, including which crate supplies `specs`. |
| [Biome](iterations.md#biomes-shared-services-and-embedded-languages) | Let CLI and LSP use the same workspace queries. Give every embedded range a single mapping back to its host. Keep windows isolated. Biome’s 250 ms quiet period would itself exceed the proposed local diagnostic budget. |
| [Oxc](iterations.md#oxcs-bindings-graph-and-edits) | Link every occurrence to a binding and keep the reverse list. Preserve the route through aliases. Scope internal IDs to one build. Treat arena reuse and dense storage as optimizations to measure. |
| [Ruff](iterations.md#ruffs-diagnostics-fixes-and-cli) | Recover at enclosing boundaries, classify unsupported input separately and test both preservation and idempotence. Only plain trailing ASCII trivia qualifies for the first fix. |
| [ty in the Ruff repository](iterations.md#tys-project-queries-and-both-servers-in-the-ruff-repository) | Compare incremental results with a fresh project after every edit. Track unsuccessful lookups so creating a missing file can repair the answer. Measure the effect of explicit revisions before adopting a query framework. |

## Implementation order

1. **Freeze the examples.** Use [twelve proposed navigation pairs](navigation.csv). Paths are relative to upstream `rattle/tests/`. Spans are zero-based, half-open UTF-8 bytes. Ten pairs are definition queries. Two are related proof locations. A proof location conveys no verdict.
2. **Build one in-memory Rust library first.** Separate text and positions, the two syntax modules, and resolution. A request takes a snapshot, target, file and byte position. Return locations, binding status and coverage. Keep the current source, token ranges and a compact outline. Reparse changed files before optimizing individual bodies.
3. **Add a host and thin front ends.** Keep filesystem permissions, overlays, configuration and scheduling in the host. Try a typed stdio LSP loop with ordered updates and cancellable reads. Run the demonstration through the library, a read-only CLI check and all three local clients on Apple Silicon. Compare CLI and LSP only on identical inputs.
4. **Expand from A to the project.** Read literal rules as data, follow named exports, and visit unopened importers. Invalidate locations separately from export identity. Compare fresh and incremental results through deletion, restoration, aliasing and shadowing. Check real packaging and session sharing early in each client.
5. **Add writes last.** Require protected ranges, verified candidate output and a stable second pass before enabling formatting or fixing. Keep the [public preview requirements](../plan.md#decisions-and-scope) intact. Compiler execution, proof work and a Rattle implementation remain later milestones.

## Measurements and reproduction

| Directory under Rattle’s tests | Regular .rt | Surface .antt | Combined bytes |
|---|---:|---:|---:|
| first_programs | 25 | 0 | 57,686 |
| programs/separate | 3 | 8 | 12,749 |
| prover/imports | 3 | 7 | 7,612 |
| **Total** | **31** | **15** | **78,047** |

The Git tree also contains one .rt symlink. The 25 Rust-dialect files dominate the count. Only six .rt files contain the literal `specs.`. None of the 46 files has a carriage return or trailing ASCII spaces or tabs. Add deliberate positive whitespace cases, an astral character before a Rattle use, and mixed-line-ending refusals. Measure the SDK separately. The core directory alone has 10,733,849 bytes in regular .rt and .antt files across its packages.

**Location experiment.** Apply each of [ten upstream edits](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/tests/programs/separate/edits.sh#L6-L25) separately in memory. Predict the ten site offsets from replacement lengths and compare with a fresh text scan. All 100 comparisons agreed. Nine offsets moved. **Six moved while the editor line and UTF-16 column stayed identical.** An edit to the generic body of `best`, for example, shifts the later contract without changing its line or column. The scan verifies positions only. Symbol roles come from source review.

**Dependency experiment.** Enumerate all 512 three-node directed graphs, allowing self-loops, and change each of three providers. Compare a reverse walk with all possible simple paths. Direct-only refresh missed a dependent in 384 of 1,536 cases. The transitive walk matched every time. This tests reachability on a deliberately exhaustive small model. It gives no estimate of real-world frequency or language semantics.

Run the optional [read-only replay](replay.py) from the Rattle Tools root with Python 3.10+ and Git supporting `--no-lazy-fetch`. The argument is a local checkout of the upstream repository containing the pinned objects. It reads Git blobs, checks all twelve relationships against separately reviewed lines and byte columns, verifies the ten positions and roles in the plan, and runs both experiments. It never evaluates upstream shell or build files.

```sh
python3 docs/research/replay.py /path/to/anthropics/rattle
RATTLE_CHECKOUT=/path/to/anthropics/rattle python3 -B -m unittest discover -s docs/research -v
```

The [regression suite](test_replay.py) deliberately changes disposable inputs. A token can match while its destination is wrong. The [factory review](factory-review.md#fixture-integrity) records the cases, including all five redirects to the equation. These are checks on hand-reviewed examples. A future resolver must derive the answers from the source with no access to the expected results.

For the [factory staffing comparison](factory-review.md#scope-and-staffing), run `python3 docs/research/staffing.py` with Python 3.10+ and no upstream checkout. It compares task order and human review time on the M1 dependency graph. Its units are hypothetical. The test command above also runs the small scheduling examples.

### Source revisions

| Repository | Examined commit |
|---|---|
| Rattle Tools | [bb38f67](https://github.com/denbezrukov/rattle-tools/tree/bb38f67ae6528946059ae0b685ba86a292808b1a) |
| Rattle including AnTT | [3237c14](https://github.com/anthropics/rattle/tree/3237c1496bb7566637d2bacf51c67d8c984d4e56) |
| Biome | [1309b6f](https://github.com/biomejs/biome/tree/1309b6fdd848942c59d758e2b764f63974d38691) |
| Oxc | [0f34a2a](https://github.com/oxc-project/oxc/tree/0f34a2a761a35c87abb6b173490665a127e4aab7) |
| Ruff including ty | [01397a1](https://github.com/astral-sh/ruff/tree/01397a117be1973821743ecb44715606de277111) |

The Oxc crates cited here were unchanged from the [plan’s earlier Oxc revision](https://github.com/oxc-project/oxc/tree/3036525a26225767d83cd036c76201ee6c19aec1). The other three upstream heads matched the plan’s pins. The review examined source, tests and documentation. No upstream build, verification job, editor session or product latency benchmark ran.
