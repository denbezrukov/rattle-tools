# Rattle Tools project plan

**Design proposal · Revised 21 December 2026 after [100 source investigations](research/iterations.md) and [100 editor review questions](research/editor-review.md)**

The goal is to make Rattle and AnTT projects easy to work on in VS Code, IntelliJ IDEA, Zed, and CI. A developer should be able to follow a contract into its specification, edit both files, and run checks offline without installing a compiler. This document describes intended behavior. The [Rust core](../crates/core/src/text.rs) includes checked byte spans. Editor qualification and performance measurements remain open.

Start with [one live contract](#live-contract-navigation-in-milestone-1). The first question is whether changing an unsaved AnTT export can update an unchanged Rattle caller in each editor. The [implementation checklist](superpowers/plans/2026-12-20-live-contract-navigation.md) defines the work and evidence required to answer it.

## Decisions and scope

Build a reusable Rust engine that supports everyday editing without a compiler. Prioritize Rattle and support AnTT as a first-class language. Give all three editors the same core capabilities and measure product performance from milestone 1. Keep the engine portable so it can migrate to Rattle when the language and host toolchains are ready.

The working executable name is `rattle-tools` so it can coexist with `rattle`. Package registration remains open.

Use [Anthropic's research preview](https://github.com/anthropics/rattle/tree/3237c1496bb7566637d2bacf51c67d8c984d4e56) as a pinned language reference and test corpus. Track language compatibility by commit, review changes to syntax and behavior explicitly and preserve licenses and notices for any reused source or fixtures.

**First public preview.** Ship the command line, documented Rust libraries, one language server and three desktop integrations together. Target macOS arm64, Linux x86-64 and Windows x86-64. Start development on macOS arm64. Linux also runs the optional reference comparisons. Publish internal previews for tested combinations only. Require all nine editor and host cells to demonstrate the core workflow before the public preview. A store listing is independent of preview distribution. Record exact client builds and installation methods.

**Outside the preview.** User-facing compiler and proof integration, complete type inference, macro expansion, executing project build files, arbitrary Starlark evaluation, proof search, standalone AnTT formatting, semantic rename and a public plugin API for third-party lint rules. Never represent a successful local check as a proof. Never take ownership of normal Rust files in an editor.

## What the research changed

The [source comparison and replay](research/README.md) set the order of work. Each group below links to the relevant investigations. The counts measure fixtures and a small dependency model. Product benchmarks start in milestone 1.

| Investigations | Design decision | Test that could expose a mistake |
|---|---|---|
| [1–10 · Scope](research/iterations.md#what-developers-would-get) | Build the offline workflow around one real pair first. Load selected inputs separately from SDK dependencies. | Record every file read before the first jump. Parsing the entire core directory would involve over 10 MB of regular Rattle and AnTT sources across packages. |
| [11–20 · Bindings](research/iterations.md#following-one-definition-across-three-crates) | Group signatures and equations. Keep the route through imports and re-exports. | Delete only B’s forwarding declaration. A’s callers still resolve while C loses that route. |
| [21–30 · Language boundaries](research/iterations.md#drawing-the-language-boundary) | Parse headers, bodies and embedded regions separately. Check outer framing before trusting an inner parse. | Compare the same unmatched brace in an AnTT comment in a header and inside a skipped Rattle body. |
| [31–40 · Membership and writes](research/iterations.md#project-identity-and-safe-changes) | Separate physical files, configured targets and logical names. Require verified candidate output before enabling writes. | Select C’s optimization variants without multiplying references. Reject a layout that turns a field access into a decimal. |
| [41–50 · Biome](research/iterations.md#biomes-shared-services-and-embedded-languages) | Share one workspace API. Track the coordinate space and completion status of each operation. | Put non-ASCII text before an unresolved member. Compare the exact diagnostic spans from the CLI, library and LSP on identical inputs. |
| [51–60 · Sessions and parser results](research/iterations.md#live-sessions-in-biome-and-parser-boundaries-in-oxc) | Isolate windows, discard stale requests and keep parse diagnostics independent of whether a tree exists. | Deliver an old answer after closing and reopening a document at the same version. |
| [61–70 · Oxc](research/iterations.md#oxcs-bindings-graph-and-edits) | Link uses to bindings and maintain reverse edges. Traverse indirect importers with cycle detection. | Compare the reverse set with a fresh project scan, including unopened proofs. |
| [71–80 · Ruff](research/iterations.md#ruffs-diagnostics-fixes-and-cli) | Preserve caller-owned delimiters during recovery. Report syntax, missing coverage and edit eligibility separately. | Break a balanced call and retain the next declaration. Combine a syntax error with missing input and require exit 2. |
| [81–90 · ty and Ruff servers](research/iterations.md#tys-project-queries-and-both-servers-in-the-ruff-repository) | Track failed lookups, location changes and binding changes separately. Test on disk and in memory. | Create a previously absent provider and verify that the old diagnostic clears without editing the caller. |
| [91–100 · Integration](research/iterations.md#decisions-after-comparing-the-five-repositories) | Compare every live transition with fresh analysis before optimizing reuse. Exercise all three clients early. | Delay a result across undo and compare the final editor state with the same bytes analyzed from scratch. |

## Approaches

| Approach | Benefit | Cost and decision |
|---|---|---|
| Standalone Rust engine, shared CLI and LSP, optional compiler | All three editors work offline and can analyze incomplete code. Portable modules can move to Rattle independently. | **Recommended.** Own the shared parser and a bounded resolver. Check behavior against pinned reference cases. Keep editor grammars out of the engine. |
| Build directly on Rattle's compiler and driver | Strong type and trait information, existing compiler queries and formatter. [Oxura](https://github.com/oxura/rattle-lsp/tree/ada2b3543c7e9449264fc81746e609cbb7436066) demonstrates the integration. | The [official compiler](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/README.md#L23-L31) requires x86-64 Linux. Retain this route for optional diagnostics and reference testing. |
| Delegate standalone specifications to the upstream AnTT server | It already offers definitions, hover, semantic tokens and formatting. Its Rust front end can accept a host resolver. | Its [advertised capabilities and import tests](research/iterations.md#what-developers-would-get) leave the cross-language overlay, completion and reverse search to us. Use supported standalone examples for later comparisons. Keep a single owner of both live documents. |
| Separate semantic implementations in each editor | Maximum use of native APIs. | Repeats name resolution and diagnostics across clients and CI. Use native code for client integration only. |

## Engineering guardrails in milestone 0

Run the [M0 rehearsal](factory/README.md) before the first product PR. The [implementation tasks](superpowers/plans/2026-12-20-factory-pilot.md) follow the [factory design](superpowers/specs/2026-12-20-factory-design.md). Start with one implementer, independent review and explicit human approval for each merge. Pin the task, acceptance criteria and verifier before the change. Demonstrate that correct fixtures pass, deliberate defects fail and a stopped worker cannot advance its work. Keep publication manual while permissions remain unverified.

Use the [100 review passes](research/factory-review.md) as a record of what to challenge. Measure review effort and waiting time during real product work. Reassess once tasks 01–03 have merged and again at 08, 12 and 15. Add parallel workers only after measuring a bottleneck they can relieve. The workflow proposal and its tests do not establish that repository protections are enabled.

## Live contract navigation in milestone 1

**Deliverable.** On macOS arm64, demonstrate one read-only analysis library, a disk-based check and a stdio server with local VS Code, IntelliJ IDEA and Zed adapters. Use an isolated copy of [A’s caller](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/tests/programs/separate/a/src/lib.rt#L15-L29) and [A’s specification](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/tests/programs/separate/a/specs/Lib.antt#L4-L9). No Rattle compiler, Bazel, AnTT executable, network connection or prebuilt project cache is needed to run it.

**Internal scope.** Use an explicit development-only `--pair` option for `check` and `lsp`. Bind `src/lib.rt` and `specs/Lib.antt` under one authorized root to one target. The CLI uses `--workspace` or the working directory. The server uses one explicit workspace folder. This mode exercises structural syntax checks, public specification names, qualified contract uses, definition and member completion. Label the limited coverage in check output and client setup. Never infer this mode when discovery fails. Replace the temporary binding with normal target selection in milestone 2, keeping the pair as a regression fixture.

**Acceptance sequence.** Start each independent case from the original pair. Keep the disk unchanged during editor tests. Positions on the wire use zero-based lines and UTF-16 columns. Source spans below are half-open UTF-8 bytes.

| Action | Required observation |
|---|---|
| Select `larger` at caller position (25, 29) | Caller bytes `[740,746)` lead to the primary signature at spec bytes `[161,167)`, wire range (7, 11) to (7, 17). The other use at `[376,382)` agrees. |
| Leave `specs.` immediately before the closing brace | Offer `larger` at the caret. Selecting the brace itself gives no member definition. Restore the caller. |
| Remove the signature and its equation from the open spec | A complete empty export table produces two missing-member diagnostics on caller lines 16 and 26. The stale jump and completion disappear. A fresh CLI check still reads the original pair. |
| Undo, then repeat the removal and close without saving | Each restoration brings the jump and completion back and clears both diagnostics, even before a watcher event. |
| Delay a response across an edit or undo | Discard obsolete results, including those for an unchanged caller. A delayed edit must leave newer text untouched. No automatic write action is enabled. |
| Break an expression inside the balanced body of `best` | Report a local syntax error and retain the following `max` declaration and its contract navigation at their updated offsets. |
| Make the provider unreadable in a separate disk copy | Report incomplete coverage and exit 2. A readable, complete provider with both defining lines removed gives exit 1. The original gives exit 0 for the stated scope. |

**Boundary.** The fixture contains imports, trait implementations and async code. Preserve their text and boundaries without claiming full body, SDK, type or proof analysis. Require a second spelling and shifted source locations so a lookup table keyed by `larger` or fixture offsets fails. General project membership, direct call resolution, shadowing, related proofs and complete reverse search enter milestone 2. Writes and public distribution enter milestone 3.

**Implementation order.** Follow the [20 implementation tasks](superpowers/plans/2026-12-20-live-contract-navigation.md) in dependency order. A passing protocol transcript establishes the covered server behavior. Each real editor must also demonstrate that both languages share a session.

| Tasks | Question to settle before moving on |
|---|---|
| [01–08 · Core](superpowers/plans/2026-12-20-live-contract-navigation.md#core) | Can the library find both uses, follow the signature and recover the later contract after a broken call? |
| [09–12 · Host and CLI](superpowers/plans/2026-12-20-live-contract-navigation.md#host-and-cli) | Do disk checks and live sessions agree on identical bytes, while keeping unsaved changes private to one window? |
| [13–15 · Language server](superpowers/plans/2026-12-20-live-contract-navigation.md#language-server) | Does the server update the unchanged caller and suppress obsolete work across undo, cancellation and reopen? |
| [16–18 · Local editors](superpowers/plans/2026-12-20-live-contract-navigation.md#local-editors) | Can each client navigate offline, restore unsaved text after a server restart and reject a late insertion? |
| [19–20 · Measurements and sign-off](superpowers/plans/2026-12-20-live-contract-navigation.md#measurements-and-sign-off) | Are the cold and warm measurements reproducible and all three client runs documented for the same revision? |

The [editor design](superpowers/specs/2026-12-21-editor-delivery-design.md) and [verification plan](superpowers/plans/2026-12-21-editor-delivery.md) propose additional checks for tasks 15–20. In particular, hold the old completion until the entire intended change has arrived. A first keystroke or a hidden suggestion alone cannot establish that an obsolete edit was rejected.

## Proposed command line

The following table describes the public preview. The temporary pair mode above has narrower checks and no writing commands.

| Surface | Preview behavior |
|---|---|
| `rattle-tools check [paths]` | Read-only syntax, lint, formatting and project diagnostics within supported coverage. Text or versioned JSON output. |
| `rattle-tools lint [paths]` | Run documented rules with stable identifiers and severity settings. `--fix` applies only the explicitly allowed and rechecked edits. |
| `rattle-tools format [paths]` | Write supported Rattle files. `--check` reports differences without writing. Explain every refused file and distinguish protected items from unknown input. |
| `rattle-tools lsp` | Standard input/output transport. All clients use the same binary and analysis queries. Logs go to standard error. |

**Scope and settings.** Paths default to the current directory. Use the nearest `rattle-tools.toml` within the workspace root per file. Resolve includes and excludes from the containing directory. Do not merge parent settings implicitly. Apply CLI flags over project settings over defaults. Configuration covers file selection, width, rule levels and target overrides. Direct paths honor exclusions. Excluded files cannot receive fixes. The editor can still show local syntax and explain the exclusion. Allow authorized read-only resolution inputs outside the command target set.

**Reporting.** Normalize CLI and editor results to the same file, target, bytes and settings before comparing. Record a stable code, severity, half-open byte range, message, related targets, origin and permitted edits. Include per-pass coverage and counts of discovered, eligible, examined, excluded and blocked files, independent of filters. Sort JSON deterministically. Keep logs off protocol and machine-output streams.

**Default name checks.** Check duplicate crate identities, ambiguous roots, literal local dependencies, explicit local imports, named re-exports and qualified references to local spec exports. A provably absent name in a complete supported scope is an error (exit 1). A missing or unreadable manifest, unmodeled wildcard or unavailable input that prevents a required decision is incomplete (exit 2). Deleting `larger` in A invalidates A’s callers and B’s re-export before save. Pinpoint the broken edges and mark dependent results unavailable without cascading errors.

Preview checks exclude transitive SDK validation and arbitrary generated, macro and inferred names. When an SDK is absent but a local binding is exact, show the limitation without failing that check. If a missing provider could change an enabled check’s answer, report incomplete coverage. Report loose-file scope explicitly. A request to check a project target cannot degrade silently to loose-file mode.

**CI completeness.** Use the following priority order. Report status on the remaining state after a successful write. Apply the same rules to a single file or a directory.

| Exit | Meaning | Example |
|---|---|---|
| 2 | Incomplete requested work or invocation failure. This overrides findings. | Zero eligible inputs, a directly excluded sole path, unsupported required syntax, unreadable required dependency, unresolved configuration, unsafe replacement or failed I/O. |
| 1 | A completed error finding or a difference from the requested format in a read-only check. | A syntax error that alone prevents dependent lint or formatting passes. Record those passes as blocked by syntax. |
| 0 | All in-scope preview checks ran with no remaining configured errors or read-only formatting differences. | An unchanged file, warning-only results or a successful repair with no remaining errors. |

A check requests only the documented checks available for each supported file kind. Standalone AnTT receives surface and name checks. Formatting targets only `.rt`. A directory scan counts other file kinds separately. Disabled rules and explicitly out-of-scope capabilities do not imply failed checks. An unsupported input that blocks an enabled check is incomplete. Never translate missing coverage into an empty green result.

**A successful preview demonstration** starts with a direct call in [crate A](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/tests/programs/separate/a/src/lib.rt#L15-L28). Jump from the call to `max`, then from `specs.larger` to its AnTT declaration. Follow the [re-export in B](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/tests/programs/separate/b/specs/Lib.antt#L4) to that same definition. Find Usages includes unopened files. Typing `specs.` offers `larger`. Breaking an expression inside a balanced body keeps the next function navigable. Run the same demonstration in all three editors, offline.

## Architecture

```text
VS Code              IntelliJ IDEA              Zed
   └───────────────────────┼──────────────────────┘
                  standard LSP over stdio
                           │
                    rattle-tools lsp     CLI     library consumers
                           └──────────────┬────────────┘
                                workspace and IDE queries
                           ┌──────────────┼─────────────────┐
                     semantic index   lint and format   optional checks
                           └──────────────┤                  │
                             Rattle and AnTT syntax    compiler worker
```

**Initial Cargo workspace.** Put source text, both syntax modules, diagnostics and resolution in `crates/core` (`rattle-tools-core`). Put root authorization, disk inputs, live snapshots and scheduling in `crates/host` (`rattle-tools-host`). Put the executable, CLI presentation and typed LSP adapter in `crates/cli` (`rattle-tools`). Dependencies point from the executable through the host to the core. Keep the first core free of third-party runtime dependencies. Add library crates when separate consumers or measurements justify a boundary.

**Portable core.** Provide Rust libraries for source ranges and diagnostics, Rattle and AnTT syntax, semantic analysis, lint and formatting. Consumers can inspect syntax without creating a workspace. Return a tree, token stream and diagnostics for interactive parsing. A workspace query takes an immutable snapshot, selected target, file identifier and byte offset. It returns owned locations, occurrences, suggestions or diagnostics with certainty and coverage. Internal handles belong to one file, tree, semantic build and generation. Never permit a stale handle to address a new tree at the same text version.

**Host layer.** Own paths, settings, discovery, filesystem events, document overlays, scheduling, subprocesses, serialization and client communication. The CLI and LSP share these services. The portable core has no editor SDK, filesystem, network or process dependencies. Confine procedural macros, asynchronous runtimes and protocol libraries to the host. A workspace starts in a single process without a persistent daemon. Track transitive features and require an in-memory build and test of the core without host dependencies.

**Query results.** A completed lookup returns an exact binding, a proven absence, ambiguity or an unknown answer with a reason. Keep the operation’s coverage separate. A missing provider means unknown. A readable, fully indexed set of exports without the requested member means absent. A damaged equation can leave a trustworthy signature intact. A damaged header that could change the candidate set blocks a negative answer. Distinguish an inapplicable cursor position from a failed lookup.

### Syntax and resilient editing

Use a hand-written Rust lexer and recursive-descent parser with precedence parsing for expressions. Retain the source once and require ordered token and trivia leaves to cover every byte exactly once. Synthetic leaves have zero width. Index item signatures first and parse body interiors on demand. A whole-file check visits every reachable body including those never queried in an editor. Start with file-level reparsing. Reuse relative body facts only when content, owner, dialect, scope and dependency inputs match.

Follow [Rattle's split parser](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/compiler/syntax/README.md#L5-L13). Each recovery step must consume input, finish an enclosing production or stop. [Ruff's recovery loop](https://github.com/astral-sh/ruff/blob/01397a117be1973821743ecb44715606de277111/crates/ruff_python_parser/src/parser/mod.rs#L708-L759) provides a model for returning enclosing delimiters to the caller. Preserve the next declaration whenever framing is known. Mark the uncertain suffix of an unterminated literal or comment as damaged. Preserve earlier unaffected declarations. Distinguish invalid source from unsupported forms and resource limits. Bound token count, nesting, traversal, formatting and destruction. The [upstream deep cases](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/compiler/syntax/tests/src/deep.rt#L9-L37) include 100,000 levels. Require a bounded refusal or a correct answer without a crash.

**Framing.** Use checked byte offsets and flat, file-owned storage first. Give skipped tokens a range and retain final trivia even in an empty file. Budget parsing, tree construction, walks and destruction separately. A skipped body is first delimited by Rattle rules, even when it contains an AnTT region. An inner scanner finding a closing brace cannot repair uncertain outer framing. Follow the [upstream boundary cases](research/iterations.md#drawing-the-language-boundary), including multiline clauses that must start immediately below the opening brace.

**AnTT.** Treat clauses, ghost blocks and proof expressions as embedded regions. Retain the original character column, line-start context, owner, lexical bindings and byte range per revision. Account for nested comments, strings, escaped identifiers and byte literals containing braces. Use independent bounded parses and compose each parent mapping once. Follow [Biome's offset-aware embedded parsing](https://github.com/biomejs/biome/blob/1309b6fdd848942c59d758e2b764f63974d38691/crates/biome_service/src/file_handlers/html/parse_embedded_nodes.rs#L1461-L1481). Navigation uses half-open ranges. Completion can include the insertion position after a trailing dot immediately before a closing delimiter.

Support surface `.antt` files with declaration and import parsing, outline, local diagnostics, hover, references and name completion. Treat `.core.antt` as a separate unsupported format. Defer mixfix elaboration and generated theorem semantics to optional tooling. A standalone AnTT session lacks the generated binder and module context of a Rattle clause.

### Names, projects and updates

**Project membership.** Read literal `rattle_library`, `rattle_binary` and `program_test` declarations as data. Model the pinned [core dependency and source defaults](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/bazel/rules.bzl#L390-L398), label shorthand, explicit dependencies and test variants. Never run Starlark during discovery. Distinguish the logical crate name from its full configured target. Reject collisions in one program and isolate unrelated roots. A target override can resolve ambiguity. Index `.rs` files only as explicit members of Rattle targets and keep normal Rust editing independent. Track lexical file kind separately from module dialect. A Rust-dialect `.rt` file can still carry contracts. An explicit `.rs` member uses Rust identifiers for words such as `ensures` and forbids contracts. Re-evaluate each submodule. Discover standalone AnTT libraries from `antt-project.json`.

Choose the most specific containing root for real files. Stay inside authorized roots. Keep virtual files isolated unless the client explicitly associates them with a project. A loose file still gets syntax, outline, local scope and Rattle formatting. Track physical input identity and logical target ownership separately. Detect link cycles and refuse writes through ambiguous aliases.

**Authorized roots.** The CLI uses the working directory unless given `--workspace`. Editors use explicit workspace folders. A path argument selects work inside an authorized root. Find the nearest enclosing `MODULE.bazel` inside the root to interpret `//` labels. Resolve [AnTT mounts](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/antt/docs/packaging.md#L314-L322) relative to their project. A sibling outside authorized folders needs an explicitly added root. No project file can grant access. Opening only a nested folder retains loose-file features with a visible limit on project coverage.

**Target variants.** Default checks and Find Usages cover ordinary source targets. Enable test-only sources and dependencies on explicit test selection. Coalesce [optimization variants](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/tests/defs.bzl#L117-L138) only when source membership, dialect, relevant options and dependencies match. Require a target override when different contexts yield different answers for a file. Show the selected scope and deduplicate only sites with the same identity.

**Demo configuration.** Open [the Rattle module directory](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/MODULE.bazel#L1-L8), one level below the checkout. Select `tests/programs/separate` recursively for ordinary A, B and C targets. Read needed dependencies inside the authorized root, including implicit `library/core` and C’s explicit `library/std`. Honor core’s opt-out from depending on itself. Load interfaces on demand and count what the first jump reads. Search all selected packages including unopened files. The [parent genrule](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/tests/programs/separate/BUILD.bazel#L4-L18) does not supply these packages and must never run. Use the same selection for reference checks and timed queries.

**Navigation.** Use [Oxc's bidirectional links](https://github.com/oxc-project/oxc/blob/0f34a2a761a35c87abb6b173490665a127e4aab7/crates/oxc_semantic/src/builder.rs#L870-L872) for declarations and occurrences. Add distinct bindings and token ranges for a namespace prefix and its terminal name. Resolve `specs` through the selected crate’s actual public exports. A module declaration alone does not export every member. Follow named aliases and re-exports with cycle detection. Retain intermediate sites for explanations. Resolve parameters before shadowed ghost imports. Give proof links their own relationship and require an owner and matching answer signature. No match implies no known link.

**Aliases and scope.** Collect plain ghost imports across their file, module, trait or impl. Resolve argument expressions in the earlier environment. Keep the local binding distinct from the original definition. As a milestone 2 proposal, Go to Definition follows an explicit alias to its origin, while Find Usages started on the alias selects that binding. Test the origin’s broader usage set separately. Always follow unaliased re-exports. Keep the alias policy open for review against the imports fixture.

**Coverage.** A known local definition can remain usable under incomplete project coverage. Keep missing, ambiguous and unknown results distinct. Include unopened reverse importers in Find Usages. Return coverage and confidence through the library. [LSP references](https://github.com/microsoft/language-server-protocol/blob/f0e04f524315ea1e9d431437c6a566abdc1b59cb/_specifications/lsp/3.17/language/references.md#L54-L67) carry locations without a completeness flag. If the requested search cannot be complete, report the reason visibly and fail that request before sending a misleading partial set. Verify presentation in every client.

**Recomputation.** Keep separate facts for file syntax, body content, source locations, exported names and contract dependencies, following [ty’s scope queries](https://github.com/astral-sh/ruff/blob/01397a117be1973821743ecb44715606de277111/crates/ty_python_core/src/lib.rs#L80-L115). Track unresolved candidates through directory membership and configuration generations as well as positive edges. [ty’s tests](https://github.com/astral-sh/ruff/blob/01397a117be1973821743ecb44715606de277111/crates/ty_module_resolver/src/resolve.rs#L3087-L3134) cover both a newly present file and a deleted preferred candidate. Re-evaluate the selected target on structure or build changes. Rebase spans after movement. Publish new edges and facts together. Start with explicit revision counters and reverse edges. Introduce a general query engine only after profiling.

**Invalidation tests.** In the [edit replay](research/README.md#measurements-and-reproduction), nine of 100 offsets moved and six of those kept the same line and UTF-16 column. Rebuild locations even when exports compare equal. In milestone 1 recompute the pair and compare each transition to a fresh analysis. In milestone 2 walk the reverse graph transitively with a visited set. Refresh old and new dependents on relinking. Direct-only refresh missed a caller in 384 of 1,536 modeled provider changes. Test cycles, missing candidates and the real A → B → C chain separately.

**Editor lifecycle.** Use full-text synchronization and UTF-16 wire positions in the preview. Internally use UTF-8 bytes. Handle CRLF as a unit, distinguish lone CR and keep Unicode line separators inside LSP lines. Clamp overlong columns per protocol. Never split a scalar, a surrogate pair or a CRLF in an edit. Track editor session, open generation, document version and relevant dependency generations. Apply notifications in order before coalescing work. A version-only update may reuse content. Do not replay an old positional request on new text. Honor cancellation.

A live overlay owns open contents. At close reread disk or remove a deleted file even before its watcher event. Reconcile membership after watcher registration, gaps or overflow. Fall back to an on-demand scan if necessary. A single publisher combines only current results, clears old diagnostics with empty arrays and refreshes affected open dependents even on unsaved spec edits. Keep simultaneous windows isolated.

### Lint and formatting safety

Start with three rules. Both semantic rules are opt-in warnings and never edit code. Keep the mechanical rule enabled as a warning. A project may raise a warning to an error.

| Rule | When it fires | When it abstains |
|---|---|---|
| `shadowedGhostImport` | A contract occurrence resolves to a parameter that hides an eligible ghost import of the same spelling. Show both locations. | Incomplete scope, ambiguous candidates or an imported use outside that binding. |
| `duplicateGhostImport` | Two plain ghost imports in the same scope have equal resolved providers, names and aliases. | Constructors, argument-bearing imports, different scopes or uncertain identity. |
| `trailingWhitespace` | Terminal ASCII spaces or tabs in ordinary Rattle trivia. | Protected ranges, comments, strings and uncertain lexical boundaries. Only this rule offers a preview fix. |

A safe editing action needs a complete supported file. Disable edits in damaged or unsafe contexts. Never suggest weakening a contract to hide a diagnostic.

**Prerequisites.** Check trivia once per file, duplicate imports once per scope and shadowing only at eligible contract uses. Report why a requested rule could not run. Severity never grants edit permission. Add the [reference formatter’s refusal cases](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/tools/format/tests/src/cases.rt#L111-L128) for field access, tuple commas, adjacent ampersands and contract spacing before enabling writes.

**Formatting.** Begin with declaration spacing, indentation, blocks and simple lists. Use successful, pinned upstream examples as exact default-style oracles. Keep refused and unsupported cases separate. Preserve the precise bytes of AnTT interiors, comments, macro token trees, custom or uncertain derive items and items under a qualified skip attribute. [Rattle’s formatter](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/tools/format/README.md#L9-L27) documents refusals and mixed-ending cases. Preserve uniform line endings and decline unsafe mixtures. A protected slice must retain its meaning and layout context, including a sensitive starting column, even when surrounding text moves. Defer a width override if it would alter that context.

**Writes.** A syntax error, uncertain boundary or unsupported check blocks mutation of the affected file. Share the protection map across lint and format. Build one candidate in memory. Preview lint fixes are only positive-length deletions. Deduplicate identical edits and merge adjacent compatible deletions in the same trivia span. Reject the whole file’s batch on conflict. In release builds, reparse and compare significant token text and order, tree roles, comment ownership and protected bytes. Allow only separator cases covered by explicit fixtures. Require a second format pass to be stable and a second fix pass to propose nothing. Check both operation orders.

CLI writes stage a sibling temporary file and preserve required permissions. Refuse aliases, recheck content and file identity immediately before replacement, abort on detected conflicts and report earlier successes separately. Replacement is atomic per file where the filesystem supports it. A race with an external writer can still occur after the final check. In editors require guarded versioned automatic actions. Document formatting responses contain [unversioned edits](https://github.com/microsoft/language-server-protocol/blob/f0e04f524315ea1e9d431437c6a566abdc1b59cb/_specifications/lsp/3.17/language/formatting.md#L102-L108), so test each client’s behavior after intervening typing. Disable unsafe automatic application.

## Editor contracts and distribution

During milestone 1, launch one local binary per editor workspace, register both languages and exercise definition, member completion and pushed diagnostics. Check both file-opening orders, a delayed edit, undo, close and restart. Evaluate the pinned [AnTT TextMate grammar](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/antt/editors/antt.tmLanguage.json#L1-L17) and [Tree-sitter requirements](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/antt/editors/tree-sitter/README.md#L3-L19) before writing replacements.

For the public preview, each desktop client should provide language recognition, immediate coloring, configuration, executable discovery, activation and actionable startup errors. All three expose the same diagnostics, outline, Go to Definition, Find Usages, hover, basic name and contract completion, safe fixes and Rattle document formatting. Keep server-defined semantics shared. Native presentation can differ. The preview does not require custom panels.

| Client | Adapter choice | Release check |
|---|---|---|
| VS Code | TypeScript [language client](https://code.visualstudio.com/api/language-extensions/language-server-extension-guide) and [TextMate grammars](https://code.visualstudio.com/api/language-extensions/syntax-highlight-guide) for both languages. | Install the VSIX in a clean profile. Check activation from either language, restart and format on save. |
| IntelliJ IDEA | Thin Kotlin plugin with [native LSP](https://plugins.jetbrains.com/docs/intellij/language-server-protocol.html) and file types for both languages. Target unified IDEA 2026.1.4+ with the LSP module. | Exercise navigation across files, usages, completion and previewed edits in a sandbox IDE. Older builds, Android Studio and open-source IDE builds are outside the initial matrix. |
| Zed | Rust/Wasm launcher using Zed’s built-in client. Use [Tree-sitter](https://zed.dev/docs/extensions/languages#grammar) only for local language definitions. | Install separate Rattle and AnTT definitions or reuse compatible installed ones. Test one adapter serving both names. Verify captures and unsaved cross-language updates in the real client. |

**Zed.** Keep Tree-sitter in the Zed integration. The shared libraries and server use the standalone parser. An extension that defines a language needs a grammar. A [multi-language server adapter](https://github.com/zed-industries/zed/blob/ea378e1a69fad0984c8507b5dfa1f3e126348d6c/docs/src/extensions/languages.md#L638-L651) can attach to definitions from other providers. [Biome’s separate GritQL grammar](https://github.com/biomejs/biome-zed/blob/2a77cb41b87dc7d8fc4bad150b93dc974c0b89c4/extension.toml#L53-L55) illustrates the distinction. Choose the minimal ownership model that works in a clean profile under [Zed’s publishing rules](https://zed.dev/docs/extensions/publishing/prerequisites). Evaluate the [IVRZ-da grammar](https://github.com/IVRZ-da/tree-sitter-rattle/tree/3ca2061cbe8233fb4fdb7d830417c1709bb6400a) and [upstream AnTT grammar](https://github.com/anthropics/rattle/tree/3237c1496bb7566637d2bacf51c67d8c984d4e56/antt/editors/tree-sitter) first. Check provenance, notices, generated files, ABI and query compatibility. Verify an injection that excludes the outer braces. Exercise [clause boundaries](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/compiler/syntax/tests/src/items.rt#L296-L319) and [proof expressions](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/compiler/syntax/tests/src/expressions.rt#L197-L232) in Zed, including braces in byte literals and nested comments. A scanner can find the correct endpoint while an injection still includes the outer delimiters.

**Open client risks.** The [Linux editor trials](research/editor-review.md#linux-editor-trials) reproduced a stale completion in VS Code and measured the guest ranges inside Zed. The [grammar experiment](research/editor-review.md#grammar-experiment) covers host ranges, incremental parsing and guest parsing. Repeat the workflow with the actual adapters. Test acceptance after a provider change, trusted launch, genuine discard in IDEA and live Zed edits. See the [client findings](superpowers/specs/2026-12-21-editor-delivery-design.md#client-findings). All three plugins remain unverified.

**Installation.** Produce versioned host archives and editor artifacts with integrity metadata. Prepare release artifacts separately from the offline installation test. Zed’s registry requires an external server. Resolve an explicit user-level executable or a trusted installed binary outside the project. Reject repository-controlled overrides. No automatic download in the preview. Check compatible versions and capabilities before enabling actions. Missing or incompatible binaries leave basic coloring working and provide a setup message. On restart replay current buffers before serving results.

**Session boundary.** Use one server for both languages per editor workspace. Keep other windows separate. Verify that unsaved changes in either language update the other, followed by undo and close. A combined local extension cannot prove released-package behavior. Test the actual separated packages before proposing a bridge. If they cannot share live documents, keep that cell unverified and revisit packaging. A daemon requires a separate design decision.

## Optional compiler and proof checks

Introduce user-facing checks after the preview, first through an explicit CLI command and then through editor commands where the client permits. Reference comparisons during preview development run in isolated test infrastructure only. Run explicitly requested checks on a supported trusted host, initially x86-64 Linux. Disable external execution by default, including when a client supplies no workspace trust information. [Anthropic warns about untrusted code and caches](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/README.md#L70-L76). Isolate caches, bound resource use and provide cancellation. Ordinary discovery and editing run offline and never invoke project commands.

Initially require saved inputs for compiler checks. Record tool versions, invocation type, target, settings, dependencies, inputs and outcome. Expire results after a relevant edit. If the full input set is unknown show only a historical result. Keep local syntax, compiler, trial proof and full verification results distinct. A handwritten answer, a [development trial or leftover artifact](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/docs/REFERENCE.md#L42-L54) cannot establish a current verdict. Identify failed, skipped and unproved checks and any axioms. Do not send source to remote services automatically.

## Moving the implementation to Rattle

Keep one set of executable behavior tests independent of implementation language. Portable Rust code should favor explicit data structures, bounded integer offsets, simple functions and narrow dependencies. Require a documented justification for a new core dependency that would need replacement. Avoid manual emulation of every current Rattle limitation. [The Rust dialect can change method selection](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/tests/dialect/README.md#L93-L103) and [today's runtime lacks host features](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/docs/GUIDE.md#L275-L280). Passing the same tests matters more than compiling unchanged source.

1. Establish versioned language-neutral fixtures for tokens, recovered syntax, resolved names, diagnostics, edits, formatted bytes, CLI behavior and LSP transcripts. Exclude unstable IDs and timing from equality. Review expected results against independent examples. Agreement between two backends alone can reproduce the same error.
2. Trial UTF-8 byte and UTF-16 position mapping first. It has a small interface, difficult inputs and [an existing Rattle example](https://github.com/oxura/rattle-lsp/blob/ada2b3543c7e9449264fc81746e609cbb7436066/src/wire.rt#L82-L148). Run identical fixtures through separate Rust and Rattle executables. Keep Rust as the production default while target support is incomplete.
3. Move parsing, formatting, lint, resolution, workspace services and finally CLI and LSP transport in that order where dependencies permit. Prefer whole implementations behind the same process boundary over a permanent per-node foreign interface.
4. Switch only after supported hosts build reproducibly, the required runtime APIs exist, the shared suite has no unexplained differences, all editor smoke tests pass and latency and memory stay inside the agreed budgets. Ship a reversible preview before retiring Rust. Keep the last known-good binary available for rollback.

The target is a full Rattle engine, CLI and language server. Minimal editor-specific SDK adapters may stay in their required languages. Keep supporting Rust library consumers until a compatibility implementation or a documented major-version transition has a tested downstream example. Avoid a silent change from local calls to subprocesses. Maintain the standalone Rust implementation indefinitely if Rattle never meets the gates.

## How to decide whether it works

| Milestone | Evidence required to advance |
|---|---|
| 0. [Engineering guardrails](#engineering-guardrails-in-milestone-0) | Demonstrate the local handoff and negative checks against a human-approved baseline. Record untested controls and keep them disabled. |
| 1. [Live contract navigation](#live-contract-navigation-in-milestone-1) | Pass the two-file sequence through the library, CLI where applicable, stdio and all three local clients offline on macOS arm64. Retain the transcript, client evidence and cold and warm baselines. |
| 2. Project-wide navigation | Replace explicit pair membership with literal target discovery and per-file settings. Pass all twelve navigation cases, exact reverse sets, alias, missing-provider and indirect invalidation tests against fresh analysis, including unopened files. Repeat the workflow with the full selection in all three editors. |
| 3. Toolchain preview | Lint and formatting are deterministic in the CLI and editors. The preview support matrix passes offline installation, failure and interactive tests. Publish explicit unsupported cases. |
| 4. Deeper checks | On Linux compare compiler-backed outcomes, handling of failed builds, stale results and proof status against pinned reference runs. Repeat standalone tests with the compiler absent. |
| 5. Migration | Run behavior comparisons for each candidate Rattle component. Change defaults only when the migration gates hold. |

**Milestone 2 failure cases.** Remove A’s export and diagnose the two direct uses and B’s broken re-export. Mark downstream queries unavailable with the cause attached. Remove only B’s forwarding in a separate run and keep A’s answers. Test loss and recreation of a provider, changes to mounts and target settings, and cycles. As a separate stress case, [zlib’s blocks exports](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/examples/zlib/blocks/specs/Lib.antt#L4-L26) mix named exports with wildcards. When an unsupported wildcard could supply the requested name, report incomplete coverage.

**Minimum coverage for the preview.** At the pinned revision use all regular tracked files in `rattle/tests/first_programs`, `rattle/tests/programs/separate` and `rattle/tests/prover/imports`. For all 31 `.rt` files, require lossless lexing, correctly bounded bodies and clauses, a complete item outline and body parsing without spurious errors on the valid originals. Macro payloads can remain opaque. For the 15 surface `.antt` files require lossless text, correct imports, declaration names and ranges. AnTT bodies need balanced regions and the named references exercised below, without claiming complete term resolution. Pin expected outlines and occurrence lists from source review. Include malformed variants of each language to verify local recovery.

Of these 31 Rattle files, 25 use the [Rust dialect](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/tests/first_programs/README.md#L1-L5). Only six contain the literal `specs.`. The [census](research/README.md#measurements-and-reproduction) excludes one symlink and found no carriage returns or trailing ASCII spaces or tabs in any of the 46 files. Test the link separately. Publish results by dialect and feature. Add direct Rattle syntax and recovery cases, byte literals in contracts, custom derives, Unicode, CRLF and controlled trailing whitespace. Cover the larger source tree separately. A clean run on the original fixtures alone would never demonstrate a positive whitespace fix.

Require formatting fixtures for declaration spacing, block indentation and simple lists, each with a changed and an already formatted case. Add refusal or preservation cases for comments, macros, multiline AnTT and damaged syntax. Include positive and negative examples for every lint. The larger compiler and library trees are additional stress and comparison corpora. Publish their coverage gaps separately.

**Navigation fixtures.** Use the [three-crate example](https://github.com/anthropics/rattle/tree/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/tests/programs/separate) and [imports example](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/tests/prover/imports/src/lib.rt#L55-L75). Use the [twelve source-based pairs](research/navigation.csv) as the portable expectations. The [replay](research/replay.py) checks token spans, relationship kinds and reviewed destinations at the pin. The future resolver must establish the relationships independently. Line numbers below are one-based.

- A lines 20 and 26 lead to the `max` declaration and parameter `x` on line 25.
- `larger` at A lines 16 and 26, B line 32, B proof line 51 and C spec line 13 leads to A's `specs/Lib.antt` line 8. At A line 26, its zero-based byte column is 31 and its UTF-16 column is 29.
- In the imports fixture, `bound` at 58 and `limit` at 65 resolve to `specs/Sizes.antt` line 7. The parameter on line 71 shadows that import at 72.
- Separate related-proof cases link A's `max` and `Tally::new` to `proofs/Lib.antt` lines 21 and 24. Return these as related locations in the library. Show links through hover where supported.

For `larger`, require eight results without declarations (five uses, two imports and one re-export) or nine with the primary declaration. Its equation belongs to the same logical definition and contributes no separate result. Check the client, protocol and library separately against these expected locations. Lines are one-based. Both column counts start at zero.

| File | Line | Byte column | UTF-16 column | Role |
|---|---:|---:|---:|---|
| [`a/specs/Lib.antt`](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/tests/programs/separate/a/specs/Lib.antt#L8) | 8 | 11 | 11 | Primary declaration |
| [`a/specs/Lib.antt`](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/tests/programs/separate/a/specs/Lib.antt#L9) | 9 | 0 | 0 | Defining equation |
| [`a/src/lib.rt`](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/tests/programs/separate/a/src/lib.rt#L16) | 16 | 31 | 29 | Use |
| [`a/src/lib.rt`](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/tests/programs/separate/a/src/lib.rt#L26) | 26 | 31 | 29 | Use |
| [`b/proofs/Lib.antt`](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/tests/programs/separate/b/proofs/Lib.antt#L9) | 9 | 24 | 24 | Import |
| [`b/proofs/Lib.antt`](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/tests/programs/separate/b/proofs/Lib.antt#L51) | 51 | 73 | 68 | Use |
| [`b/specs/Lib.antt`](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/tests/programs/separate/b/specs/Lib.antt#L4) | 4 | 28 | 28 | Re-export |
| [`b/src/lib.rt`](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/tests/programs/separate/b/src/lib.rt#L32) | 32 | 35 | 34 | Use |
| [`c/specs/Lib.antt`](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/tests/programs/separate/c/specs/Lib.antt#L5) | 5 | 24 | 24 | Import |
| [`c/specs/Lib.antt`](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/tests/programs/separate/c/specs/Lib.antt#L13) | 13 | 33 | 33 | Use |

**Quality controls.** Use a pinned corpus of valid, intentionally invalid and incomplete inputs. Split results by category and record unsupported syntax. Run strict comparison on trusted fixtures with the reference compiler when available. Require lossless token reconstruction, terminating recovery, no panics, no incorrect automatic edits and stable range conversion. Compare open, edit, dependency change, rename on disk, delete, undo and close sequences with cold analysis. Test stale work explicitly by delaying an old request past a newer edit.

Track a three-by-three matrix with editor version, host build, package identity and evidence per cell. Include offline launch, file association, navigation in both directions, edit without saving, visible partial coverage, delayed fixes, failure handling and restart. Missing evidence is untested. All nine cells start untested.

**First baseline.** On the two-file fixture measure library and end-to-end stdio separately. Record cold launch to a correct jump, warm definition and completion, edit to local syntax diagnostics, unsaved provider change to caller diagnostics and clearing, files read and retained memory. Repeat with the full three-crate selection in milestone 2. Keep the workloads separate. Advancing from milestone 1 requires correct answers and a recorded baseline. The timing goals below remain proposals.

**Proposed performance targets.** No product measurements exist yet. On a fixed Apple Silicon machine record CPU, memory, OS, release build, corpus revision and run conditions. For the three-crate example collect at least 100 valid warm operations per method and workload after explicit warm-up. Aim for p95 below 50 ms for hover, definition and completion, and below 100 ms from a small edit to receiving local diagnostics. Include client serialization, queues and any debounce. [Biome’s 250 ms quiet period](https://github.com/biomejs/biome/blob/1309b6fdd848942c59d758e2b764f63974d38691/crates/biome_lsp/src/session.rs#L81-L92) would exceed this target on its own. Give current local syntax priority and schedule heavier work separately.

Check expected answers and freshness before reporting latency. Count missing, canceled and wrong results separately. Also report cold time to a useful answer, full-tree throughput, bodies rechecked, peak memory and retained memory after 100 open/close cycles. Run three paired trials by platform and compare against same-binary noise. Investigate reproducible regressions above 10%. Measure proof jobs independently.

## Open implementation decisions

The initial crate split, pair fixture and transcript checks are specified above. Start with a typed stdio loop and one owner for ordered changes. Confirm protocol dependency versions through cancellation and shutdown tests. Decide final grammar distribution and release tooling after client trials. Confirm alias usage semantics during milestone 2. Measure retained bytes and reparse counts before setting cache limits or adding a general-purpose query engine. New required runtimes, reduced editor parity, automatic project execution or a different migration goal require an explicit design decision.
