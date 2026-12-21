# Can all three editors pass the same workflow?

Five rounds of twenty review questions trace the [project plan](../plan.md) from the first source span to a reversible implementation change. Each question is phrased so that yes accepts the recommendation. Numbers 01–20 in the owner column refer to the [existing M1 tasks](../superpowers/plans/2026-12-20-live-contract-navigation.md). Later milestones still require their own task review. The rows are design checks, not a count of tests run, fixes shipped or human approvals.

Use the [editor design](../superpowers/specs/2026-12-21-editor-delivery-design.md) for source links and the [supplemental plan](../superpowers/plans/2026-12-21-editor-delivery.md) for the client trials. A negative result should identify the failing input, observed output and first layer that diverged. Rerun the same case after a fix and keep a passing control.

## Round 1 — Can the source model support exact selections?

Follow the [pinned fixture](../superpowers/plans/2026-12-20-live-contract-navigation.md#fixture-contract), [Rattle's scanner tests](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/compiler/syntax/tests/src/items.rt#L296-L319) and [Biome's embedded parsing](https://github.com/biomejs/biome/blob/1309b6fdd848942c59d758e2b764f63974d38691/crates/biome_service/src/file_handlers/html/parse_embedded_nodes.rs#L1461-L1481). Check one parent mapping per level. Their languages and coordinate systems differ.

| ID | Owner | Question | Recommendation and check |
|---|---|---|---|
| 001 | M0 | Should the current head and base both matter? | Recheck both before handoff. A new commit needs fresh evidence, independent verdicts and human approval. |
| 002 | M0 | Should the pilot serialize changes to `lib.rs`? | Finish the active product assignment before granting another. Reconcile the integrated tree and the same journal. |
| 003 | 01 | Should a checkout with rewritten line endings fail? | Compare the two fixture Git blobs and lengths of 1,323 and 222 bytes before testing positions. |
| 004 | 01 | Can an empty insertion at EOF be valid? | Accept an empty range there. Reject reversed spans, out-of-bounds endpoints and a split UTF-8 scalar. |
| 005 | 02 | Should we count the two units of a supplementary character? | Round-trip both edges. Reject the middle unit for an edit and reject a byte inside its encoding. |
| 006 | 02 | Should CRLF count as one break? | Reject the interior edit boundary. Test lone CR and LF separately and keep U+2028 on its LSP line. |
| 007 | 02 | Can an overlong column and a missing line differ? | Clamp only the column. Include a trailing empty line and require caller byte 740 to map to (25, 29). |
| 008 | 03 | Does every consumed byte need a home? | Rebuild the source from adjacent leaves. Dropping the trailing comment must fail even without a newline. |
| 009 | 03 | Should nesting and token exhaustion be tested separately? | Lower each limit independently. Require bounded `resource.limit` reporting and safe traversal and drop. |
| 010 | 03–04 | Should an apostrophe in a dotted name change byte detection? | Compare `.b'` with a literal at a word boundary. Exercise rollback after a malformed byte and the next closing brace. |
| 011 | 04 | Can a matching brace still give a wrong guest span? | Assert both raw interiors and ownership, including leading trivia. Keep the two delimiters in the host. |
| 012 | 04 | Should nested comments and escaped names hide braces? | Run byte literals, strings, `«}»` and nested `{- -}` through each supported region kind. Compare the next host token. |
| 013 | 04 | Should an uncertain end stop confident navigation? | Mark damage locally. Avoid turning the remainder into an apparently valid independent guest file. |
| 014 | 05 | Can the body of `best` break while `max` survives? | Delete `[634,643)`. Require the comma error at `[634,635)`, `max` at `[676,679)` and the later jump from `[731,737)`. |
| 015 | 06 | Should a signature and equation form a single export? | Choose `[161,167)` as the primary range. Exclude the equation head at `[190,196)` from duplicate suggestions. |
| 016 | 06 | Can a broken equation leave the header useful? | Retain a trustworthy header. Damage to a possible export header blocks a definitive absence. |
| 017 | 06 | Should two competing signatures be ambiguous? | Return ambiguity. Treat three ordinary imports and private declarations as insufficient evidence for a public member. |
| 018 | 07–08 | Can a caret and a token lookup at the same byte differ? | On Dot offer one insertion at 740. A definition lookup on the closing brace yields no member. |
| 019 | 07 | Should matches require a real contract site? | Track qualifier, dot and member separately. Include decoys in comments, strings and unrelated bodies and exclude them from results. |
| 020 | 08 | Can the spelling change without rewriting the algorithm? | Rename both sides to `greater`. Require both adjusted jumps to `[161,168)` and exactly one new suggestion. |

## Round 2 — Who owns the live text?

Use [tasks 09–15](../superpowers/plans/2026-12-20-live-contract-navigation.md#host-and-cli) and the [typed transport trial in Ruff's workspace](https://github.com/astral-sh/ruff/blob/01397a117be1973821743ecb44715606de277111/Cargo.toml#L158-L159). Test the actual subprocess independently of the scheduler. A scheduler barrier and a proxy delay exercise different faults.

| ID | Owner | Question | Recommendation and check |
|---|---|---|---|
| 021 | 09 | Should the authorized pair be the complete read set? | Instrument reads. Expect two sources on Base, zero outside the root and no project commands or SDK discovery. |
| 022 | 09 | Should an in-root link to an outside file be refused? | Check physical containment before reading. Exercise a link cycle, a missing provider and an injected permission failure. |
| 023 | 10 | Should the CLI ignore every unsaved edit? | Keep disk at Base during Remove and require exit 0. Check a temporary disk copy of Remove and require exit 1. |
| 024 | 10 | Can two failures have one exit status? | Combine Break with Unavailable. Require exit 2, both causes and the useful local syntax finding. |
| 025 | 10 | Should identical JSON survive repeated runs? | Compare the entire output twice. Require schema 1, pair scope, stable order, coverage and clean stdout. |
| 026 | 11 | Can two windows have different answers on the same paths? | Open one changed and one original provider. The unchanged window retains the two jumps. |
| 027 | 11 | Should close win over a late watcher? | Drop the overlay and reread the file immediately. Repeat with a deleted provider and expect incomplete coverage. |
| 028 | 11–12 | Does identical text at a later version still matter? | Allow reuse of analysis while updating the publication stamp. Reject a result for the old version. |
| 029 | 12 | Can a provider move without changing its exported name? | Insert the note at 150. Expect `[169,175)` and no old destination even if resolution is reused. |
| 030 | 12 | Can a caller move without changing wire coordinates? | Insert 21 bytes at 630. Require the site at `[761,767)` and the same wire start (25, 29). |
| 031 | 12 | Should reopening at version 1 invalidate older work? | Finish the previous worker last. Reject it by session and open generation, including after undo. |
| 032 | 13 | Should packet length count bytes? | Split a multibyte payload across reads, concatenate the next frame and require one coherent reply per request. |
| 033 | 13 | Should unsupported roots stop startup? | Check missing and multiple roots, a valid local path with spaces and an unrelated URI. Count unauthorized reads. |
| 034 | 13–14 | Can a client send version zero? | Set `didOpen.textDocument.version` to 0. Increase it on full changes. Close and reopen at version 0 with a fresh open generation. Reject the old answer. |
| 035 | 14 | Should a missing provider and a removed export look different? | Warn once per incomplete interval. Only Remove gives two `spec.missingMember` errors on Base. |
| 036 | 14 | Should undo send an empty diagnostic array? | Observe both exact ranges disappear on the unchanged caller. Repeat for genuine close and after connection recovery. |
| 037 | 14 | Should canceled requests and superseded requests be distinguishable? | Test them separately. Expect one `RequestCancelled` or `ContentModified` response and no late stale notifications. |
| 038 | 15 | Can an obsolete worker finish after the current one? | Hold Remove, publish undo, then deliver Remove. Compare the final state with a fresh pair analysis. |
| 039 | 15 | Should the proxy wait for every character of `other`? | Record the held response ID. Release after the full expected caller arrives, even if the client first sends only `o`. |
| 040 | 15 | Can a stale suggestion still match the filter? | Try `larg` and provider-only Remove separately. Trace the old ID and cancellations and compare the entire final buffer. |

## Round 3 — Can a real client hide a failure?

Read the [pinned client findings](../superpowers/specs/2026-12-21-editor-delivery-design.md#client-findings). Run native clients with network access disabled after staging dependencies. Keep per-client wire evidence and direct observations of the UI.

| ID | Owner | Question | Recommendation and check |
|---|---|---|---|
| 041 | 16 | Should both VS Code languages activate explicitly? | Declare both activation events. Start once from each language in a clean local profile and count client starts. |
| 042 | 16 | Should `.core.antt` be excluded separately? | Check the selector and outbound messages for the longer suffix. A general `.antt` association can match both. |
| 043 | 16 | Should the extension validate the launch arguments? | Run with a path containing spaces. Observe exactly `lsp` and `--pair`, with no extra `--stdio` or shell parsing. |
| 044 | 16 | Should settings tests use real workspace trust? | Inspect the effective launch with a machine setting, folder override and untrusted folder. Repeat outside the default test launcher. |
| 045 | 16 | Should the client handle a diagnostics queue without version support? | Wait for both Remove errors, undo and inspect the wire clear and UI. Separately delay already-sent diagnostics in order. Keep the worker race in task 15. |
| 046 | 16 | Should a missing capability count as failed startup? | Remove completion from initialize. Keep coloring, supply an actionable message, restore the binary and verify a successful jump. |
| 047 | 17 | Should both file types share a native descriptor? | Use unified IDEA 2026.1.4 with the LSP module. Record one process and the selected project root in both opening orders. |
| 048 | 17 | Should IDEA use an application-local executable? | Set a path outside the project. Test a project setting, a link back into the tree and a missing program without running project code. |
| 049 | 17 | Can line normalization matter in IDEA? | Compare the text actually sent with disk. Use LF for the shared Base run and check a CRLF copy against its live representation. |
| 050 | 17 | Should a dirty tab count as closed only after a real discard? | Require `didClose`, unchanged provider bytes and current caller results. A save or undo invalidates the trial. |
| 051 | 17 | Should restart include hidden unsaved text? | Record the new process and both opens. Check the first useful answer and errors before any manual edit could trigger recovery. |
| 052 | 17 | Can one IDE process mask a leak between windows? | Test the same canonical project in isolated IDE processes. If blocked by project locking, document the gap. |
| 053 | 18 | Should Zed identify each language on one adapter? | Verify `language_ids`, both actual IDs, the same worktree and a single server session. Repeat with reverse opening order. |
| 054 | 18 | Should Zed launch be checked above the Wasm layer? | Inspect scoped path, argument and environment precedence. Leave the client unverified if a workspace override can take effect. |
| 055 | 18 | Is an actual guest range needed? | Compare both guest layers with the host's raw captures. Exercise byte braces, comments, truncation and recovery after edits. |
| 056 | 18 | Should both grammar sources be reproducible? | Pin sources, generation inputs, notices, CLI, ABI and queries. Compare every changed expected tree before accepting an update. |
| 057 | M3 | Should the packaged language providers be retested? | Repeat the workflow with the real distribution split. Count sessions and test missing definitions and missing completion guidance. |
| 058 | 19 | Should correctness precede a timing sample? | Reject the wrong range or revision before ranking. Check p95 of 1 through 100 ms equals 95 ms. |
| 059 | 19 | Should warm numbers carry a noise estimate? | Require at least 100 valid observations per warm workload per trial, three pairs, raw failures, cold starts and retained memory. |
| 060 | 20 | Can a missing row prevent M1 sign-off? | Remove one client result deliberately. Require all three offline runs and the baseline on the same macOS arm64 product revision. |

## Round 4 — What breaks beyond the pair?

Use [Oxc's two-way links](https://github.com/oxc-project/oxc/blob/0f34a2a761a35c87abb6b173490665a127e4aab7/crates/oxc_semantic/src/builder.rs#L870-L872), [ty's resolution tests](https://github.com/astral-sh/ruff/blob/01397a117be1973821743ecb44715606de277111/crates/ty_module_resolver/src/resolve.rs#L3087-L3134), [the navigation table](navigation.csv) and [the approved research cases](README.md). Check exact locations as well as counts.

| ID | Owner | Question | Recommendation and check |
|---|---|---|---|
| 061 | M2 | Should discovery start inside the authorized module? | Select the three ordinary targets below `tests/programs/separate` from the Rattle module. Do not execute the parent genrule. |
| 062 | M2 | Should a target be more than its short crate name? | Keep configured identities distinct. Detect a collision in one program and avoid conflating independent roots. |
| 063 | M2 | Should default dependencies be tested? | Include the implicit core library, its own opt-out and C's explicit standard library. Inspect what the first jump reads. |
| 064 | M2 | Should an AnTT mount stay inside authorized roots? | Require an explicitly authorized sibling root. Expose incomplete coverage when a mount would escape and keep loose-file features. |
| 065 | M2 | Should settings follow each file? | Resolve the nearest configuration within its authorized root. Change a nested setting and compare with a fresh project. |
| 066 | M2 | Can a test-only target change a binding? | Select ordinary targets by default. Compare explicit test selection and require disambiguation when answers differ. |
| 067 | M2 | Can dialect differ from extension? | Exercise contracts in Rust-dialect `.rt`. Index `.rs` only for explicit target members and keep normal Rust handling intact. |
| 068 | M2 | Should a qualifier and a member have separate bindings? | Check the namespace token independently of the terminal name. An ordinary module declaration grants no public export by itself. |
| 069 | M2 | Should proof links be checked separately? | Check owners and matching signatures for `max` and `Tally::new`. A name match alone cannot create a proof relationship. |
| 070 | M2 | Should all twelve forward examples be pinned? | Check exact destination spans including the local call, parameter, five `larger` uses, imports fixture and related proofs. |
| 071 | M2 | Should references include unopened files? | Require five uses, two imports and one re-export. Check eight unique locations and nine with the primary declaration. |
| 072 | M2 | Should aliases keep local identity? | Trial origin jumps and binding-local usages separately against `bound` and `limit`. Confirm that proposal before freezing expectations. |
| 073 | M2 | Should local parameters win over a ghost import? | Test the shadow at lines 71–72 and the earlier environment for import arguments. Preserve both declaration ranges. |
| 074 | M2 | Should removing A differ from removing B's forwarding? | Diagnose two direct uses and the broken re-export for A. Removing just B's edge leaves A's answers intact. |
| 075 | M2 | Can a wildcard make absence unknowable? | Test the zlib blocks example. Keep the requested lookup incomplete when a wildcard may supply that name. |
| 076 | M2 | Should an import cycle terminate without inventing a binding? | Track visited target and binding identities. Compare cycles with and without a reachable direct declaration. |
| 077 | M2 | Should provider recreation repair a prior miss? | Remove, restore and relocate the provider with no caller edit. Check both file events and an on-demand refresh. |
| 078 | M2 | Should every dependency edit be compared to cold analysis? | Change an indirect export, body, mount and source position separately. Compare ranges, errors, affected searches and coverage. |
| 079 | M2 | Can a local jump survive an incomplete project? | Return a proven local target. Fail an incomplete reference search visibly before returning a misleading partial list. |
| 080 | M2 | Should all three clients rerun the expanded workflow? | Repeat discovery, unsaved edits, jumps, hover and usage checks. Record native declaration flags and missing UI support separately. |

## Round 5 — When is it safe to distribute or replace a tool?

Use the [preview gates](../plan.md#how-to-decide-whether-it-works), [optional checks](../plan.md#optional-compiler-and-proof-checks) and [migration gates](../plan.md#moving-the-implementation-to-rattle). Test installed artifacts. A local development build only identifies what to investigate.

| ID | Owner | Question | Recommendation and check |
|---|---|---|---|
| 081 | M3 | Should corpus results be separated by dialect? | Report 31 regular Rattle inputs, including 25 in the Rust dialect, and 15 surface AnTT inputs. Exercise the excluded link separately. |
| 082 | M3 | Should tests add errors absent from the source corpus? | Seed CRLF, trailing ASCII whitespace, damaged constructs and custom derives alongside unchanged inputs. Check both recovery and refusal. |
| 083 | M3 | Should the shadow lint require a resolved use? | Require the parameter and hidden ghost-import locations. Abstain on incomplete scope, ambiguity or an unrelated use. |
| 084 | M3 | Should duplicate ghost imports require the same provider? | Compare plain imports with identical scope, names and aliases. Exclude argument-bearing imports and constructors. |
| 085 | M3 | Should whitespace fixes be confined to ordinary trivia? | Delete only terminal ASCII spaces and tabs. Refuse changes to comments, strings, embedded text and uncertain regions. |
| 086 | M3 | Should a single conflicting edit stop the file? | Collapse exact duplicates and compatible adjacent deletions in the same trivia. Reject a conflicting batch without partial application. |
| 087 | M3 | Should formatting be tested twice? | Use changed and already formatted declarations, blocks and lists. Reparse in release mode, compare protected bytes and require idempotence. |
| 088 | M3 | Should disk replacement check identity as well as bytes? | Stage a sibling temporary, preserve permissions and recheck immediately. Report the remaining race and earlier successful files separately. |
| 089 | M3 | Should a previewed action lose permission after a change? | Pause before preview and again before apply. Change each input, close and reopen, then require zero stale writes and a successful current control. |
| 090 | M3 | Should installs work without network access? | Prestage verified host archives and editor artifacts. Use clean profiles and test missing, incompatible and restored binary paths. |
| 091 | M3 | Should a store listing be independent of release evidence? | Test the actual VSIX, IDEA distribution and Zed packages with the intended launch method. Keep publication separate. |
| 092 | M3 | Should one failing platform block a public preview? | Require all nine combinations of the three editors and three hosts. Label internal results by tested combination only. |
| 093 | M4 | Should compiler checks require explicit trust? | On Linux start only a trusted, requested run on saved inputs. Verify ordinary editor work still passes with no compiler. |
| 094 | M4 | Should changes to dependencies expire compiler outcomes? | Record the invocation, toolchain, inputs, settings and target. Show historical status only when the dependency closure is unknown. |
| 095 | M4 | Should proof states stay separate? | Distinguish local errors, build failures, skips, trial answers, full verification and axioms. A leftover artifact cannot establish a current proof. |
| 096 | M4 | Should cancellation be tested under resource limits? | Cancel a bounded job with isolated caches. Verify ordinary navigation continues and late proof output cannot replace current results. |
| 097 | M5 | Should position conversion be the first migration trial? | Run identical language-neutral vectors through separate Rust and Rattle executables. Compare failures as well as successful round trips. |
| 098 | M5 | Can two implementations agree on a mistake? | Retain independently reviewed expected ranges and diagnostics. Ignore unstable IDs and timing only when comparing semantic output. |
| 099 | M5 | Should a backend switch be reversible? | Require reproducible builds, runtime support, editor checks, agreed budgets and zero unexplained differences. Exercise fallback to the previous binary. |
| 100 | M5 | Should existing Rust library users have a tested transition? | Build a downstream example. Keep the compatible implementation or explicitly test and document a major-version transition. |

## Grammar experiment

This is a local feasibility result on Linux x86-64. It isolates a possible cause of lost editor highlighting. It cannot certify Zed, a distribution model or the language server.

1. Build the [Rattle candidate](https://github.com/IVRZ-da/tree-sitter-rattle/blob/3ca2061cbe8233fb4fdb7d830417c1709bb6400a/src/scanner.c#L518-L525) and [AnTT candidate](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/antt/editors/tree-sitter/README.md#L3-L19) with Tree-sitter CLI 0.27.3 and ABI 15. Preserve the relative path to AnTT's word list. The original suites passed 152 and 6 cases respectively.
2. Run the injection query against the [runtime revision used for the probe](https://github.com/tree-sitter/tree-sitter/blob/80e2aa24464f4388d5436f9f13cd02bb46f0ff9c/lib/include/tree_sitter/api.h). Read the raw captured node ranges as in [Zed's syntax map](https://github.com/zed-industries/zed/blob/ea378e1a69fad0984c8507b5dfa1f3e126348d6c/crates/language/src/syntax_map.rs#L1699-L1708). Cross ten host contexts with ten interiors. All 100 included the outer braces. Both target ranges on the LF fixture were wrong by one byte at each edge.
3. In a disposable copy, keep host brace tokens around an optional interior node. Capture the inner node and preserve leading trivia. Keep a zero-length body free of spurious captures. All 100 nonempty shapes and both target ranges then matched.
4. Compare the candidate with the framing rules adapted from [Rattle's scanner](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/compiler/syntax/src/antt_text.rt#L65-L106). Combine triples of 46 text fragments with five suffixes. Exclude 258,397 generated candidates whose intended endpoint the reference did not establish, then deduplicate the retained interiors. The first run failed on three of the 213,142 distinct interiors in both cold and incremental parsing. A malformed byte literal had consumed the dot before `b'`. Resuming in word mode for that dotted name fixed all three. Rerunning the selected set produced zero disagreements and zero wrong endpoints. This compares lexical boundaries only. It cannot establish validity of AnTT terms or recovery on the excluded inputs.
5. The final candidate passed 151 of the original 152 tree expectations. One tree now had four `antt_content` children under their respective `antt_block` nodes. Changing only those four expectations in the disposable copy produced 152 passes. The highlight, injection and tag queries ran on Base. The changed tree still needs review. No upstream expectation changed here.
6. Feed the corrected host ranges into the actual [AnTT guest grammar](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/antt/editors/tree-sitter/grammar.js#L227-L250) via `ts_parser_set_included_ranges` over the full file. All 11 regions on Base parsed without tree errors. The initial matrix contained Base and 99 edits. After replacing the empty file prefix with `// note` followed by LF, the probe checked that all 100 files differed from Base and from each other. Both guest `.larger` projections matched the expected file offsets. The guest projection includes the dot. The member selected for navigation excludes it. This check uses native parsers, without loading Zed or exercising its Wasm or UI.

### Recreate the three scanner failures

Use these UTF-8 bytes between `fn f(x: u8) -> u8 ensures {` and `} { x }` without inserting any other whitespace. The final LF in each interior is significant. The expected capture ends immediately before the host's closing brace. None of these malformed cases is a claim about a valid term.

| Interior bytes in hexadecimal | Expected half-open interior |
|---|---|
| `62272e62272227207d0a` | `[27,37)` |
| `62272e62275c2227207d0a` | `[27,38)` |
| `62272e62277b27207d0a` | `[27,37)` |

For the larger comparison use the following pair of JSON arrays of fragments and suffixes. Concatenate each ordered triple with each suffix. Wrap the result in braces and append ` { x }` for the framing check. Retain the interior only when the reference closes at the intended brace. Sort unique UTF-8 byte strings lexicographically. Write each length as an unsigned 32-bit little-endian integer followed by the bytes. Both runs used SHA-256 `1c2560ea89950f4257ca16d3bb527505a4171278eb4aa9393acc3f6063b5970f`. Replace the interior of the previous tree in that order for incremental parsing.

```json
[[""," ","\t","\r","\n","\r\n","(",")","λ","⦃","⦄","🦀",".","..","@","»","«","«}»","«x»","\"","\"}\"","\\","'","b","b'","b'{","b'}'","b'{'","b'\"'","b'\\\"'","b'\\\\'","b'\\q'","b'\\x11'","--","-- }\n","-","{-","-}","{-{-}-}-}","{","}","!}","{!","{![ x ]!}","specs.","x"],[""," x"," }\n"," \n "," -- }\n"]]
```

### Recreate the guest matrix

The final guest matrix crosses ten file prefixes with ten prefixes of the second contract expression. Prepend the first to Base. Replace the original `[722,734)` with the second, accounting for the new file prefix. All remaining bytes must match. These arrays are independent of the lexical comparison above.

```json
[["// note\n","\n","\r\n","// λ 🦀\n","// β\r\n\r\n","/* comment */ ","/* 🦀 */\n","/* λ */ ","// }\n\n\n","// .larger\r\n"],[" result ≡ "," {- } {- { -} -} result ≡ "," λ β. "," b'}' ≡ "," \"}\" ≡ "," «x» ≡ ","\n  result ≡ ","\r\n   result ≡ "," -- }\n  result ≡ "," 🦀 ≡ "]]
```

### Recreate the 100 raw captures

The two arrays give the ten owners and ten bodies. Substitute their values into the following UTF-8 templates. The initial four spaces on line two are significant. Expect the capture to start at the first byte of BODY and end just before the closing brace. Compare this with the unmodified query as a negative control.

```json
[["requires","ensures","always","canceled","panics_only_if","spec","total_if","ghost limit:","ensures outcome","prove!"],[" result ≡ x "," b'}' ≡ x "," {- } {- { -} -} x "," \"}\" ≡ x "," «a}b» x "," {x} ≡ {y} "," -- } \n   x ","{![ x ]!}","🦀 λ β"," x\r\n  {- } -} y "]]
```

```text
fn f(x: u8) -> u8
    OWNER {BODY}
{ x }
```

For `prove!` use a body statement instead.

```text
fn f(x: u8) -> u8
    { prove! {BODY}; x }
```

The maintainer's project handoff includes `rattle-tools-editor-evidence-8945abc7.zip`. Request that archive from the maintainer to replay the experiment. Check `grammar/interior.patch` against SHA-256 `8945abc77296e7861b434db6ae14def055a146c633e1e742323020a34fe10cc3`. It applies only to the pinned candidate. The original source, generated parser and edited tree expectation remain outside this project.

### Check the fixture

Reproduce the two target ranges directly on the unmodified pair with Python 3 from the repository root.

```sh
python3 -I -B - <<'PY'
from pathlib import Path
src = Path("fixtures/m1/a/src/lib.rt").read_bytes()
assert len(src) == 1323
for member, start, end in [(376, 358, 427), (740, 722, 751)]:
    assert src[member:member + 6] == b"larger"
    assert src[start - 1:start] == b"{" and src[end:end + 1] == b"}"
    assert src[start:end].count(b"specs.larger") == 1
    print(start, end, src[start:end].decode())
PY
```

Compare the displayed text with the injected layer. This snippet validates the fixture boundaries only. It never loads an editor or runs a parser.

## Linux editor trials

These trials used isolated Linux x86-64 profiles with networking off. VS Code ran a disposable extension and a controlled stdio peer. Zed ran a grammar experiment with language servers disabled. The IntelliJ test ran Kotlin without the desktop. All three Rattle Tools integrations remain unverified.

### VS Code and a delayed suggestion

VS Code 1.151.1 and `vscode-languageclient` 12.0.0 ran 100 fresh profiles. Each row used ten caller texts including emoji, combining marks and tabs. Only the first request could return `member`, inserted at the original trailing dot. Later requests returned no items. The provider change replaced `one` with `two` without moving focus from the caller. The guard compared both document versions before and after the client awaited the answer.

| Change and timing | Original request canceled | Old item inserted | With the guard, canceled | With the guard, inserted |
|---|---:|---:|---:|---:|
| Unchanged control | 0/10 | 10/10 | 0/10 | 10/10 |
| Type matching `mem` before release | 0/10 | 10/10 | 2/10 | 0/10 |
| Change provider before release | 4/10 | 6/10 | 2/10 | 0/10 |
| Change provider after the resolve request | 0/10 | 10/10 | 0/10 | 9/10 |

Two more controls complete the 100 runs. Typing `other` before release resulted in two cancellations and 0/10 insertions. Dismissing the suggestion list on the provider change after the resolve request resulted in zero cancellations and 0/10 insertions. A global dismissal could interrupt an unrelated list. Treat it as a control only.

For both the matching prefix and the provider edit before release, eight of ten guarded trials returned the item to the middleware. The guard dropped all eight. A check at delivery cannot invalidate an item already held by the editor. The experiment observed `completionItem/resolve`, the accept command, the complete buffers and wire traffic. A resolve request alone does not establish visibility. Cancellation and timing can vary on replay. These are counts from this run, without an estimate of failure probability or any Rattle semantic check.

### VS Code acceptance before transmission

A second study attempted acceptance as soon as the local change to the provider completed. The test did not explicitly request a flush, force delivery or wait for dismissal between the edit and the accept command. The probe recorded local changes, command calls, the SDK's before-send and sent events, and the peer's input separately. A second completion provider offered an independent item on the same document, both alone and in a mixed list.

Each row used ten fresh profiles. All 90 attempts with an edit began before the SDK signaled that it was about to send the update. The last column counts actual caller changes before that signal. Each row tracks the selected item. Blocking the independent choice is a failure.

| Selection | When the probe dismissed the list | Insertions | Before provider send |
|---|---|---:|---:|
| No edit | None | 10/10 | No update |
| Original only | None | 10/10 | 10/10 |
| Original only | After sending the change | 10/10 | 10/10 |
| Original only | On any local provider edit | 0/10 | 0/10 |
| Original only | If the last reply contained the original | 0/10 | 0/10 |
| Independent only | None | 10/10 | 10/10 |
| Independent only | On any local provider edit | 0/10 | 0/10 |
| Independent only | If the last reply contained the original | 10/10 | 10/10 |
| Independent in a mixed list | None | 10/10 | 10/10 |
| Independent in a mixed list | If the last reply contained the original | 0/10 | 0/10 |

A send-time dismissal missed every stale insertion in this sample. Dismissing on a local event protected the caller but could suppress another provider's choice. Even checking whether the latest response contained the old item failed on mixed lists. These are negative controls for proposed fixes. The first batch was discarded because a runner script changed during execution. The figures come from the complete rerun with frozen scripts.

### Why a follow-up command can lose text

Eight separate controls tried an empty snippet with a final tab stop and a command that checked both document versions before inserting. The current item worked. A changed provider blocked the insert and an independent suggestion remained usable alone and in a mixed list. But after typing `mem`, the editor deleted those three characters before the command rejected the edit. The same loss occurred with a changed provider. Two further controls deliberately changed the caller or provider after the check and before applying the edit. Both allowed the now-stale insert. These forced interleavings test the limits of this particular approach. Reject the approach even if the basic version checks appear to pass.

### VS Code startup and close

- In ten activation profiles, declaring both language events worked in both opening orders. Without events or language configurations, the extension stayed inactive for the 1.2 second observation window. A separate control file then activated it. With one event, only that language activated it on first open. Two language configurations also worked. Eight runs used Restricted Mode and two disabled trust checks. A machine setting kept its user value when the folder overrode an ordinary setting. Repeat in a trusted folder with trust checks enabled.
- Nine separate wire traces included launch, document lifetime and an ordinary Rust file. Explicit stdio transport added `--stdio`. Omitting the field preserved both arguments. The default working directory was the project. Supplying a directory outside the project worked. The client advertised no versioned diagnostics support.
- The language selector sent both `.core.labbeta` and `.CORE.LABBETA`. An exclusion glob in lowercase missed the uppercase file. Comparing the lowercased path suffix excluded both from open, change and close in either order. Request handlers still need their own checks.
- With `openTextDocument` and `showTextDocument`, 0/4 synchronized files produced `didClose` within the trial, which waited 4.5 seconds per file for `isClosed`. Using `vscode.open` produced 4/4. The host [retains document references](https://github.com/microsoft/vscode/blob/5333c1dd678257d8b3d71cbd683e0923ad2d3d0d/src/vs/workbench/api/browser/mainThreadDocuments.ts#L327-L339) under [bounded limits](https://github.com/microsoft/vscode/blob/5333c1dd678257d8b3d71cbd683e0923ad2d3d0d/src/vs/workbench/api/browser/mainThreadDocuments.ts#L29-L38). Both controls reverted the edit before closing the tab. Neither control discarded a dirty buffer directly.

A separate run used `workbench.action.revertAndCloseActiveEditor` on a dirty provider. In two profiles of 50 cycles each, both files stayed unchanged on disk, the provider closed on the wire and the original text reopened. Every new open reused the version of the preceding revert. When the test waited for the peer to receive the dirty text, it saw that change in all 50 cycles. With immediate discard, it saw the dirty text in only 4 of 50. The other 46 cycles establish closure but cannot show recovery from a change the server never received. The peer did no navigation.

### VS Code text and positions

Two profiles opened the same 100 byte sequences with automatic decoding and with a UTF-8 request. Each used a separate in-memory fallback for one file rejected as binary. In the automatic run, 86 resulting texts matched the original bytes. With UTF-8 requested, 88 matched. Two NUL-containing examples that opened as UTF-16 in the automatic run accounted for the difference. Other changes included line endings and a leading UTF-8 BOM.

In each profile, the document API round-tripped 524 offsets inside surrogate pairs and mapped 1,188 offsets between CR and LF back to line ends. All 2,926 overlong columns per profile also clamped to line ends. Keep the original bytes, live text and actual wire text separate. Task 02 still needs to reject split scalars, surrogate pairs and interior CRLF edit boundaries in the relevant snapshot. These observations describe the host API only.

### IntelliJ document lifetime

The Kotlin trial compiled six unmodified files from the [IDEA 2026.1.4 source revision](../superpowers/specs/2026-12-21-editor-delivery-design.md#intellij-idea) with simulated file, project, document, scheduling and client services. Ten cases across ten text prefixes passed. Each of five deliberate defects failed. Restoring the original files reproduced all 100 results.

A dirty provider hidden by closing the last tab stayed open to the server and replayed on restart. Reverting before closing allowed a close. Clearing the dirty flag afterward made the file eligible for closure in a later scan. The test explicitly invoked that close. The real IDE must still demonstrate discard, message order, disk preservation and the next jump.

### Zed guest ranges and cursor checks

Zed 1.33.0 stable.403 (`3b41dc26161f439597e42a189131869c46775d8c`) loaded the original and revised Wasm grammars in separate profiles. This release differs from the source snapshot used in the [design review](../superpowers/specs/2026-12-21-editor-delivery-design.md#zed). For each grammar, three static inputs gave 11 Base regions, 100 synthetic clauses and 1,100 regions from 100 concatenated Base variants. The syntax map log recorded both braces in every original injection. The revised grammar matched all 1,211 expected interiors, including `[358,427)` and `[722,751)`. These traces cover layer construction. Live editing, visible highlighting, server sharing and launch safety remain open.

Separately, the draft scanner at `2ad02d5d8322` agreed with the adapted framing rules on 486,680 combinations and 100 rounds of 10,000 generated inputs, including early and missing closes. Substituting standalone AnTT tokens for embedded scanning disagreed on 31,979 of the million generated inputs. This comparison shares a reference model with the [grammar experiment](#grammar-experiment).

Cold and incremental parses of 380,882 distinct interiors matched the expected ranges with the revised grammar in native and Wasm runs. The first attempted fix still failed on four of these inputs. A separate Wasm harness checked 100 sequences of 12 text snapshots for stale or displaced `.larger` captures. Those edits ran outside Zed.

### Zed settings precedence

Three additional profiles used Zed's built-in Rust integration and a synthetic folder. All configured paths pointed into a nonexistent directory. Restricted Mode logged that it was waiting for trust. In a disposable sandbox with automatic trust enabled, user settings alone selected the user marker. With both settings present in a fresh trusted profile, the logged path and argument came from the folder. Both attempted launches failed as intended. No language server ran.

This checks the host's [binary selection path](https://github.com/zed-industries/zed/blob/ea378e1a69fad0984c8507b5dfa1f3e126348d6c/crates/project/src/lsp_store.rs#L787-L825). It does not exercise a Rattle extension or the trust prompt. Do not configure broad trust in a real profile. A launch that a workspace can redirect blocks qualification.

### Replay the trials

Use the maintainer handoffs `rattle-tools-editor-host-trials.zip` and `rattle-tools-editor-evidence-8945abc7.zip`. In the first archive run `python3 -I -B verify.py` to check the saved traces. Its README lists the pinned inputs, isolated commands and controls for new runs. The second archive supplies the native and Wasm grammar build recipes. Neither contains a distributable editor plugin.
