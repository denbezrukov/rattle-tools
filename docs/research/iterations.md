# 100 investigations into Rattle Tools

[Read the recommendations and measurement notes](README.md)

Each entry records a question, evidence from a pinned source or corpus measurement, and a proposed decision or falsifiable check. The checks describe future Rattle Tools behavior. They are separate from the source measurements we could run today. Ruff entries identify **ty** when the evidence comes from the type checker in the same repository.

## What developers would get

1. **What exists today?** The reviewed local commit contains only the README and plan. The README leads with a cross-file edit before save. [rattle-tools L3-13](https://github.com/denbezrukov/rattle-tools/blob/bb38f67ae6528946059ae0b685ba86a292808b1a/README.md#L3-L13) · [plan L159-165](https://github.com/denbezrukov/rattle-tools/blob/bb38f67ae6528946059ae0b685ba86a292808b1a/docs/plan.md#L159-L165)

    Make that edit the first executable demonstration. Installation, timing and editor parity remain unverified.

2. **Why run independently of the compiler?** The pinned compiler targets x86-64 Linux. Its documented bootstrap takes four to six hours on 12 cores with 32 GiB of memory. [rattle L23-31](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/README.md#L23-L31) · [rattle L52-55](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/README.md#L52-L55)

    Test on a machine without compiler binaries and with network access disabled. Keep reference builds in a separate job.

3. **Could an existing server own the experience?** AnTT advertises full sync, hover, definition, formatting and semantic tokens. Its capability list omits completion and references. Its import tests exercise files changing on disk. [server.rs L273-289](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/antt/crates/antt-lsp/src/server.rs#L273-L289) · [tests.rs L726-773](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/antt/crates/antt-lsp/src/tests.rs#L726-L773)

    Use it as a comparison for standalone files. Require a live change in an unsaved provider to reach an unchanged Rattle caller through one server.

4. **Must we build all AnTT semantics ourselves?** The Rust front end accepts a host resolver and exposes names at a position. A host still owns changes to plug-in inputs. [ide.rs L145-158](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/antt/crates/antt-elab/src/ide.rs#L145-L158) · [ide.rs L2370-2394](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/antt/crates/antt-elab/src/ide.rs#L2370-L2394)

    Try a later differential test on a standalone project with known modules. Gate embedding on portability, cost and a faithful Rattle context.

5. **What does a green check promise?** Upstream distinguishes trusted front-end translation, verified backend work and the executable that runs the compiler. An unproved build has no safety guarantee. [rattle L7-22](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/README.md#L7-L22) · [rattle L39-42](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/README.md#L39-L42) · [plan L142-146](https://github.com/denbezrukov/rattle-tools/blob/bb38f67ae6528946059ae0b685ba86a292808b1a/docs/plan.md#L142-L146)

    Name the checks that ran and their coverage. Reserve proof language for a separate, current verdict with explicit assumptions.

6. **How big is the first corpus?** Git modes give 31 regular Rattle files and 15 AnTT files across the three selected directories. One further main.rt path is a symlink into third-party sources. [plan L169-171](https://github.com/denbezrukov/rattle-tools/blob/bb38f67ae6528946059ae0b685ba86a292808b1a/docs/plan.md#L169-L171) · [first_programs L1-5](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/tests/first_programs/README.md#L1-L5)

    Pin the 46 files by mode and path. Exercise the link separately for authorized reading and refusal of ambiguous writes.

7. **Would a high pass rate imply good contract support?** 25 of the 31 regular Rattle files carry the Rust dialect marker. Only six files contain the literal text `specs.`. [bank/main.rt L1-6](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/tests/first_programs/bank/src/main.rt#L1-L6) · [plan L169-173](https://github.com/denbezrukov/rattle-tools/blob/bb38f67ae6528946059ae0b685ba86a292808b1a/docs/plan.md#L169-L173)

    Report separate results for the two dialect groups and cross-language features. A perfect result on the first 25 still leaves the main workflow untested.

8. **Which tests cannot pass meaningfully on pristine inputs?** None of the 46 files contains a carriage return or a line ending in an ASCII space or tab. Four AnTT files contain non-BMP characters, and none of the 31 Rattle files does. [plan L171-173](https://github.com/denbezrukov/rattle-tools/blob/bb38f67ae6528946059ae0b685ba86a292808b1a/docs/plan.md#L171-L173) · [a/proofs/Lib.antt L20-25](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/tests/programs/separate/a/proofs/Lib.antt#L20-L25)

    Add controlled CRLF, astral caller text and trailing trivia. Assert an actual repair and a refusal on protected text.

9. **Should startup parse the entire SDK?** The three-crate demonstration has 12,749 source bytes. Regular .rt and .antt files under library/core alone total 10,733,849 bytes, including nested packages. [plan L96-96](https://github.com/denbezrukov/rattle-tools/blob/bb38f67ae6528946059ae0b685ba86a292808b1a/docs/plan.md#L96-L96) · [core/BUILD L6-24](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/library/core/BUILD.bazel#L6-L24)

    Separate selected files from readable dependencies. Count files touched before the first exact jump and load only the needed interfaces. Measure actual target membership separately.

10. **Does the small corpus exercise wildcards?** The four selected specification roots lack simple `pub from … use *` lines. The zlib blocks root combines five such lines with explicit exports. [blocks/specs/Lib.antt L4-26](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/examples/zlib/blocks/specs/Lib.antt#L4-L26) · [plan L40-42](https://github.com/denbezrukov/rattle-tools/blob/bb38f67ae6528946059ae0b685ba86a292808b1a/docs/plan.md#L40-L42)

    Make zlib a second, deliberately incomplete trial. A missing name with a potential wildcard provider must stay unknown until export expansion is supported.

## Following one definition across three crates

11. **What is the smallest real jump?** The call inside `best` leads to `max`. The latter’s postcondition refers to a declaration in another file. Both functions mention the same specification. [a/src/lib.rt L15-29](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/tests/programs/separate/a/src/lib.rt#L15-L29) · [a/specs/Lib.antt L4-9](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/tests/programs/separate/a/specs/Lib.antt#L4-L9)

    First prove the second jump with A’s real files and a fixed project description. Then add local call resolution without requiring method inference for `x.score()`.

12. **Which bytes should a click select?** In A at line 26, `larger` occupies bytes [740, 746) in the file. The preceding ≡ makes its byte column 31 and UTF-16 column 29. [a/src/lib.rt L25-27](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/tests/programs/separate/a/src/lib.rt#L25-L27) · [plan L181-188](https://github.com/denbezrukov/rattle-tools/blob/bb38f67ae6528946059ae0b685ba86a292808b1a/docs/plan.md#L181-L188)

    Use separate ranges for `specs`, the dot and the member. Assert the exact six-byte selection, including its exclusive end.

13. **How many definitions are there?** The signature and equation spell the same name. C also has a signature followed by two equations for `largest_leaf`. [a/specs/Lib.antt L8-9](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/tests/programs/separate/a/specs/Lib.antt#L8-L9) · [c/specs/Lib.antt L11-13](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/tests/programs/separate/c/specs/Lib.antt#L11-L13)

    Group equation heads under a single symbol. Navigate to the signature and retain the other spans for outline and diagnostics.

14. **Can a direct dependency scan find all uses?** B depends on A and publicly forwards the name. C depends on B and std, imports B’s name and uses it inside the recursive definition of `largest_leaf`. [b/BUILD L6-9](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/tests/programs/separate/b/BUILD.bazel#L6-L9) · [b/specs/Lib.antt L4](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/tests/programs/separate/b/specs/Lib.antt#L4) · [c/BUILD L6-14](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/tests/programs/separate/c/BUILD.bazel#L6-L14) · [c/specs/Lib.antt L4-13](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/tests/programs/separate/c/specs/Lib.antt#L4-L13)

    Trace C → B → A. Test removal of just B’s public marker. A’s callers should retain their answers while consumers of B lose access through that route.

15. **Which reverse locations belong to users?** A physical scan found ten whole-word sites and matched the plan’s byte and UTF-16 columns. Source review gives five uses, two imports, one re-export, one signature and one equation head. [plan L181-195](https://github.com/denbezrukov/rattle-tools/blob/bb38f67ae6528946059ae0b685ba86a292808b1a/docs/plan.md#L181-L195) · [b/proofs/Lib.antt L48-52](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/tests/programs/separate/b/proofs/Lib.antt#L48-L52)

    Compare exact sets. Expect eight sites with declarations excluded and nine with the primary declaration included. Omit the equation head in both cases.

16. **Are contracts the only consumers?** B uses the name in a ghost member of a trait implementation. Its proof imports its own crate’s public name and calls it under a lambda. [b/src/lib.rt L31-36](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/tests/programs/separate/b/src/lib.rt#L31-L36) · [b/proofs/Lib.antt L7-10](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/tests/programs/separate/b/proofs/Lib.antt#L7-L10) · [b/proofs/Lib.antt L50-52](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/tests/programs/separate/b/proofs/Lib.antt#L50-L52)

    Search ghost and proof regions even when their files are closed. Deliberately omit the proof input and require a visible coverage failure for a whole-project search.

17. **Is every public child a completion candidate?** The reference distinguishes declaring a module from exporting members or forwarding an alias. The imports fixture declares Sizes while forwarding two other names. [REFERENCE.md L174-177](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/docs/REFERENCE.md#L174-L177) · [imports/specs/Lib.antt L4-10](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/tests/prover/imports/specs/Lib.antt#L4-L10)

    Drive `specs.` from visible exports. Keep `Sizes.limit` off the root list unless a supported export makes it visible.

18. **How does spelling change identity?** An impl imports `limit as bound`. An inner module imports `limit` directly. Both lead to Sizes line 7, except where a parameter shadows the import. [imports/src/lib.rt L55-76](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/tests/prover/imports/src/lib.rt#L55-L76) · [Sizes.antt L7-11](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/tests/prover/imports/specs/Sizes.antt#L7-L11)

    Record the origin and local binding separately. Check lines 58, 65 and 72 together so resolving by spelling fails the test.

19. **Can we link proofs by short name?** A has `impl-Tally-new` and B has `impl-Pair-T-new`. Each answer names a corresponding obligation under its crate’s needs alias. [a/src/lib.rt L42-48](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/tests/programs/separate/a/src/lib.rt#L42-L48) · [a/proofs/Lib.antt L7-8](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/tests/programs/separate/a/proofs/Lib.antt#L7-L8) · [a/proofs/Lib.antt L21-25](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/tests/programs/separate/a/proofs/Lib.antt#L21-L25) · [b/proofs/Lib.antt L15-16](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/tests/programs/separate/b/proofs/Lib.antt#L15-L16)

    Require a matching owner, import and obligation in the signature. Expose a related location only and test a mismatched signature as a negative example.

20. **Does losing a function body remove the export?** The language separates signatures and equations. The upstream IDE even has a mode that keeps some signatures available through holes or refused bodies. [ide.rs L139-143](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/antt/crates/antt-elab/src/ide.rs#L139-L143) · [a/specs/Lib.antt L8-9](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/tests/programs/separate/a/specs/Lib.antt#L8-L9) · [plan L40-42](https://github.com/denbezrukov/rattle-tools/blob/bb38f67ae6528946059ae0b685ba86a292808b1a/docs/plan.md#L40-L42)

    Distinguish a known header with damaged body, a complete removal of both lines and an unreadable provider. Only a complete, supported absence justifies a missing-name error.

## Drawing the language boundary

21. **Can we start with a parser for valid programs alone?** Upstream separates the grammar of valid input from error recovery and tests the exact spans. Its abstract tree leaves some concrete text for the formatter to rediscover. [syntax L7-12](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/compiler/syntax/README.md#L7-L12) · [syntax L28-30](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/compiler/syntax/README.md#L28-L30) · [format L11-12](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/tools/format/README.md#L11-L12)

    Use the grammar to check valid forms. Retain the source and a lossless token sequence so recovery and formatting can refer to every byte.

22. **What qualifies as a whole-file check?** The first parser pass skips bodies. A body can itself contain an item whose body must be visited separately. [syntax L7-9](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/compiler/syntax/README.md#L7-L9) · [items.rt L321-340](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/compiler/syntax/tests/src/items.rt#L321-L340)

    Queue bodies by owner and drain the queue for CLI checks. Insert an error two bodies deep in an unopened file and require a diagnostic there.

23. **Can one scanner frame all embedded code?** A clause uses AnTT rules, yet an enclosing skipped body is first delimited under Rattle rules. Upstream explicitly restricts unmatched characters in that context. [syntax L10-12](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/compiler/syntax/README.md#L10-L12) · [items.rt L301-309](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/compiler/syntax/tests/src/items.rt#L301-L309)

    Test the same comment in a header and inside a skipped body. Treat unreliable outer framing as damage even when the inner scanner can find an end.

24. **Where does a byte literal end?** Upstream treats an incomplete byte literal prefix as a name in some contexts. Closing quotes, escapes, preceding dots and following word characters change the result. [antt_text.rt L207-235](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/compiler/syntax/src/antt_text.rt#L207-L235) · [expressions.rt L197-232](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/compiler/syntax/tests/src/expressions.rt#L197-L232)

    Drive the scanner with lexical state. Assert the exact closing brace in both complete and mid-keystroke proof expressions.

25. **Can a formatter wrap after the first term?** The upstream multiline check inspects the byte immediately following the opening brace. Its tests accept a leading CRLF and reject a first term on the opening line when more lines follow. [antt_text.rt L31-57](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/compiler/syntax/src/antt_text.rt#L31-L57) · [items.rt L311-319](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/compiler/syntax/tests/src/items.rt#L311-L319)

    Preserve the interior and its line context. A proposed wrap that would invalidate the opening line must be refused.

26. **Does the word spec begin a clause?** An upstream test uses the same spelling as a return type and immediately afterwards as the start of a clause. Named and starred clauses also exist. [items.rt L343-352](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/compiler/syntax/tests/src/items.rt#L343-L352) · [REFERENCE.md L182-199](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/docs/REFERENCE.md#L182-L199)

    Enter embedded mode through the grammar. Verify that only the second occurrence opens the embedded region and retain the optional clause name.

27. **How deep is deep enough?** The reference exercises 100,000 nested delimiters and long chains, but caps a module test at 2,000 due to quadratic handle lookup. [deep.rt L9-37](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/compiler/syntax/tests/src/deep.rt#L9-L37)

    Budget work as well as stack depth. Exercise valid, broken and unclosed cases through parsing, traversal, formatting and drop. Report a limit separately from bad syntax.

28. **Can Rust dialect and Rust file share one flag?** A .rs file treats ghost, requires and ensures as ordinary names and forbids contracts. A .rt file may select Rust semantics and still have clauses. A submodule can switch again. [dialect L9-14](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/tests/dialect/README.md#L9-L14) · [REFERENCE.md L139](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/docs/REFERENCE.md#L139)

    Track lexical file kind separately from module settings. Test the same spelling across explicitly selected .rs and .rt siblings without taking over Rust editing.

29. **What counts as one AnTT token?** The language permits punctuation in names, escaped words and mixfix names. The imports fixture uses both `get_elem?` and `◌≈◌`. [surface-syntax.md L336-340](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/antt/docs/surface-syntax.md#L336-L340) · [REFERENCE.md L111](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/docs/REFERENCE.md#L111) · [imports/src/lib.rt L101-110](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/tests/prover/imports/src/lib.rt#L101-L110) · [Sizes.antt L13-15](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/tests/prover/imports/specs/Sizes.antt#L13-L15)

    Keep raw spelling and a separate lookup key. Test a reserved parameter written with guillemets. Preserve unsupported notation and avoid guessing its elaboration.

30. **Could a single editor grammar decide semantics?** Upstream Tree-sitter can read individual terms, has a documented 64-level bound on blocks, omits the generated parser and needs ABI 15. Core-format files have a distinct front end. [tree-sitter L3-19](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/antt/editors/tree-sitter/README.md#L3-L19) · [tooling.md L179-181](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/antt/docs/tooling.md#L179-L181)

    Test grammar generation and injection separately from resolution. Route .core.antt before .antt and exclude the former from surface checks.

## Project identity and safe changes

31. **Which directory constitutes the example project?** The parent build file creates a helper executable. The actual library and program declarations live in three subpackages. [separate/BUILD L4-20](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/tests/programs/separate/BUILD.bazel#L4-L20) · [a/BUILD L4-8](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/tests/programs/separate/a/BUILD.bazel#L4-L8) · [c/BUILD L4-14](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/tests/programs/separate/c/BUILD.bazel#L4-L14) · [plan L96](https://github.com/denbezrukov/rattle-tools/blob/bb38f67ae6528946059ae0b685ba86a292808b1a/docs/plan.md#L96)

    Start at the Rattle module root, select the example recursively and find A, B and C without running the helper. Report unsupported build expressions only when needed.

32. **Can filename conventions settle membership?** An explicit root overrides discovery. Competing .rs and .rt roots cause an error. Support files in src and proofs do not all play the same role. [rules.bzl L374-398](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/bazel/rules.bzl#L374-L398) · [rules.bzl L459-475](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/bazel/rules.bzl#L459-L475) · [dialect L9](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/tests/dialect/README.md#L9)

    Read the rule first. Check lib versus main, explicit overrides and new competing files. Preserve the difference between a discovered candidate and a reachable module.

33. **Is core the only SDK dependency?** The rules add core by default, core itself opts out and C explicitly adds std. C also names B without an explicit target suffix. [rules.bzl L390-398](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/bazel/rules.bzl#L390-L398) · [core/BUILD L6-18](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/library/core/BUILD.bazel#L6-L18) · [c/BUILD L6-14](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/tests/programs/separate/c/BUILD.bazel#L6-L14)

    Resolve shorthand to the package target. Include std as a readable dependency, avoid a core self-loop and keep dependency inputs out of the selected write set.

34. **How many C targets are there?** The test macro emits C, baseline and two O3 variants for this invocation. The helper for logical crate names takes the prefix before a dot. [defs.bzl L117-139](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/tests/defs.bzl#L117-L139) · [proofs.bzl L66-68](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/bazel/proofs.bzl#L66-L68) · [c/BUILD L6-14](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/tests/programs/separate/c/BUILD.bazel#L6-L14)

    Retain four target identities and compare their analysis inputs before pooling. Do not report the same source occurrence four times merely because code generation differs.

35. **Can a path string identify an AnTT module?** A mount can assign a dotted path to another library. Even an identical written path can resolve differently between libraries. A file without a chain of module declarations can be orphaned. [packaging.md L305-322](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/antt/docs/packaging.md#L305-L322) · [plan L92](https://github.com/denbezrukov/rattle-tools/blob/bb38f67ae6528946059ae0b685ba86a292808b1a/docs/plan.md#L92)

    Key lookup by importing library and mount view. Recheck both the manifest and parent declarations on file creation. Resolve paths only inside authorized roots.

36. **Should every proof be discoverable under specs?** Rattle gives shareable lemmas a different route through specs/Lemmas. A proofs module follows a crate-specific path and Invariants has special handling. [REFERENCE.md L13-17](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/docs/REFERENCE.md#L13-L17) · [REFERENCE.md L34](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/docs/REFERENCE.md#L34) · [REFERENCE.md L175](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/docs/REFERENCE.md#L175)

    Separate physical role, logical path and visibility. Test a public lemma and an internal proof with the same final name.

37. **Is a ghost import a sequential local variable?** It serves its entire enclosing file, module, trait or impl. Its arguments can see earlier imports. It cannot appear inside a function body. [statements L546-561](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/compiler/proving/statements/README.md#L546-L561) · [statements L569](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/compiler/proving/statements/README.md#L569)

    Collect scope declarations before resolving uses. Give argument expressions the earlier environment, and test a use before a plain import separately from a forward argument dependency.

38. **Can two imports with the same spelling be merged?** Upstream makes exceptions for constructors and the same item. Imports can supply levels or terms, including a generic whose spelling a local binder later reuses. [statements L557-565](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/compiler/proving/statements/README.md#L557-L565) · [terms.rt L17-33](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/tests/prover/imports/src/terms.rt#L17-L33) · [levels.rt L6-16](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/tests/prover/imports/src/levels.rt#L6-L16)

    Restrict duplicate warnings to plain, proven identities. Keep instantiated forms distinct or unknown. Do not offer deletion.

39. **Could whitespace normalization silently change meaning?** The reference rejects turning a field access into a decimal. Tests also distinguish a tuple from grouping, adjacent ampersands and spacing inside a contract. [cases.rt L111-128](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/tools/format/tests/src/cases.rt#L111-L128)

    Require reparse, token-order and structural comparisons plus protected-byte equality. Add these negative cases before the first write command.

40. **Must a protected item disable the entire file?** The skip test preserves one item verbatim while formatting its neighbor. The upstream formatter documents special cases for derives, carriage returns and comments. [tables.rt L35-41](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/tools/format/tests/src/tables.rt#L35-L41) · [format L15-28](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/tools/format/README.md#L15-L28) · [plan L120-124](https://github.com/denbezrukov/rattle-tools/blob/bb38f67ae6528946059ae0b685ba86a292808b1a/docs/plan.md#L120-L124)

    Share a protected-range map across lint and format. Keep supported neighbors editable only with reliable boundaries. Refuse the file on uncertainty.

## Biome’s shared services and embedded languages

41. **Where should the CLI and LSP meet?** Biome’s Workspace serves both clients. Open documents mean an active batch to the CLI and live buffers to the editor. [workspace.rs L1-29](https://github.com/biomejs/biome/blob/1309b6fdd848942c59d758e2b764f63974d38691/crates/biome_service/src/workspace.rs#L1-L29)

    Use one host API with immutable query snapshots. Compare normalized answers on identical text, settings and target, independently of protocol serialization.

42. **Does one supported flag suffice?** Biome distinguishes protected, ignored, disabled, unsupported and unrequested features. [workspace.rs L540-554](https://github.com/biomejs/biome/blob/1309b6fdd848942c59d758e2b764f63974d38691/crates/biome_service/src/workspace.rs#L540-L554) · [plan L44-52](https://github.com/denbezrukov/rattle-tools/blob/bb38f67ae6528946059ae0b685ba86a292808b1a/docs/plan.md#L44-L52)

    Keep requested scope and completion reason per pass. Standalone AnTT formatting is outside check scope, while unsupported syntax blocking a requested check must surface.

43. **Where should whitespace live?** Biome’s lossless sink attaches trivia during tree construction and accounts for pending trivia at EOF and zero-length tokens. [tree_sink.rs L128-132](https://github.com/biomejs/biome/blob/1309b6fdd848942c59d758e2b764f63974d38691/crates/biome_parser/src/tree_sink.rs#L128-L132) · [tree_sink.rs L151-188](https://github.com/biomejs/biome/blob/1309b6fdd848942c59d758e2b764f63974d38691/crates/biome_parser/src/tree_sink.rs#L151-L188)

    Start with ordered leaves and source ranges. A trivia-only file, a missing token and a final comment without newline must all round-trip byte for byte.

44. **Can recovery succeed without advancing?** Biome makes an already synchronized parser a separate outcome and wraps skipped tokens in a bogus node. [parse_recovery.rs L10-23](https://github.com/biomejs/biome/blob/1309b6fdd848942c59d758e2b764f63974d38691/crates/biome_parser/src/parse_recovery.rs#L10-L23) · [parse_recovery.rs L50-65](https://github.com/biomejs/biome/blob/1309b6fdd848942c59d758e2b764f63974d38691/crates/biome_parser/src/parse_recovery.rs#L50-L65)

    At a caller-owned delimiter, return control without an empty recovery loop. Keep skipped tokens visible and disable edits in damaged regions.

45. **Why guard tree construction after lexing succeeds?** Biome’s tree sink limits nesting to 3,072 specifically to bound recursive destruction. Input size alone cannot guarantee a shallow tree. [tree_sink.rs L8-10](https://github.com/biomejs/biome/blob/1309b6fdd848942c59d758e2b764f63974d38691/crates/biome_parser/src/tree_sink.rs#L8-L10) · [tree_sink.rs L60-83](https://github.com/biomejs/biome/blob/1309b6fdd848942c59d758e2b764f63974d38691/crates/biome_parser/src/tree_sink.rs#L60-L83)

    Choose limits from our own stack measurements. Prefer a flat arena of indices, test drop on a small-stack thread and surface a resource diagnostic on refusal.

46. **Who translates embedded offsets?** Biome’s HTML handler passes a content offset into parsing. Its sink wraps the completed node with the base. Snippet analysis has its own diagnostic offset. [parse_embedded_nodes.rs L1461-1481](https://github.com/biomejs/biome/blob/1309b6fdd848942c59d758e2b764f63974d38691/crates/biome_service/src/file_handlers/html/parse_embedded_nodes.rs#L1461-L1481) · [tree_sink.rs L197-246](https://github.com/biomejs/biome/blob/1309b6fdd848942c59d758e2b764f63974d38691/crates/biome_parser/src/tree_sink.rs#L197-L246) · [snippet.rs L5-26](https://github.com/biomejs/biome/blob/1309b6fdd848942c59d758e2b764f63974d38691/crates/biome_analyze/src/snippet.rs#L5-L26)

    Make the coordinate space explicit on each result. A clause-local range becomes file-relative once. Test diagnostics and navigation separately for double addition.

47. **How can we expose a mapping bug at the protocol boundary?** Biome’s embedded import regression varies the host wrapper, including an accented character before a Svelte script. [server.tests.rs L4298-4369](https://github.com/biomejs/biome/blob/1309b6fdd848942c59d758e2b764f63974d38691/crates/biome_lsp/src/server.tests.rs#L4298-L4369)

    Move the same clause behind ASCII, BMP and non-BMP prefixes. Apply returned ranges to the original document and assert the surrounding bytes are unchanged.

48. **Should the guest parser always run?** Biome’s Markdown tests separate recognition, unsupported nested content, configuration and idempotent formatting. [md_embeds.tests.rs L241-275](https://github.com/biomejs/biome/blob/1309b6fdd848942c59d758e2b764f63974d38691/crates/biome_service/src/workspace/md_embeds.tests.rs#L241-L275) · [md_embeds.tests.rs L294-305](https://github.com/biomejs/biome/blob/1309b6fdd848942c59d758e2b764f63974d38691/crates/biome_service/src/workspace/md_embeds.tests.rs#L294-L305)

    Always bound and protect embedded regions. Parse their interiors when an enabled operation needs them, including whole-file checks that no editor query has triggered.

49. **How should a lint express what it needs?** Biome query types associate matches with visitors, phases and required services. A missing service can produce a diagnostic. [query.rs L7-36](https://github.com/biomejs/biome/blob/1309b6fdd848942c59d758e2b764f63974d38691/crates/biome_analyze/src/query.rs#L7-L36) · [services.rs L15-35](https://github.com/biomejs/biome/blob/1309b6fdd848942c59d758e2b764f63974d38691/crates/biome_analyze/src/services.rs#L15-L35)

    Use a small explicit requirements table for three rules. Trailing trivia needs lexical certainty. Ghost warnings require exact bindings. Record why a requested rule could not run.

50. **What does a formatter need beyond token equality?** Biome models leading, dangling and trailing comments. Its printed-token tracker detects duplicates and ignores zero-width tokens. [comments.rs L734-757](https://github.com/biomejs/biome/blob/1309b6fdd848942c59d758e2b764f63974d38691/crates/biome_formatter/src/comments.rs#L734-L757) · [printed_tokens.rs L21-42](https://github.com/biomejs/biome/blob/1309b6fdd848942c59d758e2b764f63974d38691/crates/biome_formatter/src/printed_tokens.rs#L21-L42)

    Check comment ownership and real token coverage separately. Convert failed checks into a refused write even outside debug builds.

## Live sessions in Biome and parser boundaries in Oxc

51. **Can clients share one live graph?** Biome distinguishes disk and per-client views, but its shared services use the primary editor view. Tests cover promotion on close. [views.rs L1-12](https://github.com/biomejs/biome/blob/1309b6fdd848942c59d758e2b764f63974d38691/crates/biome_service/src/workspace/views.rs#L1-L12) · [views.tests.rs L7-37](https://github.com/biomejs/biome/blob/1309b6fdd848942c59d758e2b764f63974d38691/crates/biome_service/src/workspace/views.tests.rs#L7-L37)

    Keep one server per editor workspace initially. Open the same path in two windows with conflicting buffers and verify neither answer leaks.

52. **Does exclusion forbid every read?** Biome tests indexing a configured reference beyond scan targets, reading one inside an ignored folder and reporting a reference outside the project. [referenced_files.tests.rs L382-400](https://github.com/biomejs/biome/blob/1309b6fdd848942c59d758e2b764f63974d38691/crates/biome_service/src/scanner/referenced_files.tests.rs#L382-L400) · [referenced_files.tests.rs L430-475](https://github.com/biomejs/biome/blob/1309b6fdd848942c59d758e2b764f63974d38691/crates/biome_service/src/scanner/referenced_files.tests.rs#L430-L475)

    Separate permission to read, selection for checks and eligibility for writes. An excluded dependency never gains write permission through a reference.

53. **What about a file that never existed?** Biome’s watcher tests recreate a referenced file, create an import after scanning and ignore unrelated siblings. [referenced_files.tests.rs L539-588](https://github.com/biomejs/biome/blob/1309b6fdd848942c59d758e2b764f63974d38691/crates/biome_service/src/scanner/referenced_files.tests.rs#L539-L588)

    Record failed lookup candidates and watch their containing directories. An unopened provider appearing later should clear the caller’s stale diagnostic.

54. **Can a positional request safely retry?** Biome uses a non-retrying workspace for requests because a line may acquire a different meaning during an edit. [session.rs L361-384](https://github.com/biomejs/biome/blob/1309b6fdd848942c59d758e2b764f63974d38691/crates/biome_lsp/src/session.rs#L361-L384)

    Drop or return ContentModified for obsolete positional requests. Reschedule background work separately. Test a new symbol moving under an old cursor.

55. **Is diagnostic freshness just a version check?** Biome checks document version and closure and tests rapid changes. Its delayed path waits 250 ms, longer than the entire proposed local diagnostic budget. [session.rs L81-92](https://github.com/biomejs/biome/blob/1309b6fdd848942c59d758e2b764f63974d38691/crates/biome_lsp/src/session.rs#L81-L92) · [session.rs L737-770](https://github.com/biomejs/biome/blob/1309b6fdd848942c59d758e2b764f63974d38691/crates/biome_lsp/src/session.rs#L737-L770) · [session.rs L995-1008](https://github.com/biomejs/biome/blob/1309b6fdd848942c59d758e2b764f63974d38691/crates/biome_lsp/src/session.rs#L995-L1008) · [server.tests.rs L772-818](https://github.com/biomejs/biome/blob/1309b6fdd848942c59d758e2b764f63974d38691/crates/biome_lsp/src/server.tests.rs#L772-L818)

    Test an unchanged caller after a provider edit and a close/reopen reusing version 1. Guard publication with session, open generation and dependency revision. Schedule local syntax without that wait.

56. **Is a returned tree proof of a clean parse?** Oxc describes a structurally valid but possibly erroneous tree, with a separate fatal path returning an empty program. [oxc_parser L162-192](https://github.com/oxc-project/oxc/blob/0f34a2a761a35c87abb6b173490665a127e4aab7/crates/oxc_parser/src/lib.rs#L162-L192)

    Expose tree, diagnostics and completeness independently. Keep trustworthy prefixes on fatal suffix damage in Rattle. Block writes when the file is incomplete.

57. **How large can a span be?** Oxc bounds source bytes below integer and allocation limits, leaving space for counts, sentinels and padding. AnTT IDE spans use two u32 fields. [oxc_parser L130-160](https://github.com/oxc-project/oxc/blob/0f34a2a761a35c87abb6b173490665a127e4aab7/crates/oxc_parser/src/lib.rs#L130-L160) · [antt-ide L18-38](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/antt/crates/antt-ide/src/lib.rs#L18-L38)

    Use checked byte offsets and a documented host size limit. Exercise overflow in region base plus length with synthetic inputs before allocating a giant file.

58. **Is a reusable arena always a win?** Oxc’s allocator keeps its largest chunk on reset to stabilize repeated similar work. An editor may open one huge file followed by hundreds of tiny ones. [allocator.rs L25-43](https://github.com/oxc-project/oxc/blob/0f34a2a761a35c87abb6b173490665a127e4aab7/crates/oxc_allocator/src/allocator.rs#L25-L43) · [allocator.rs L99-116](https://github.com/oxc-project/oxc/blob/0f34a2a761a35c87abb6b173490665a127e4aab7/crates/oxc_allocator/src/allocator.rs#L99-L116)

    Start with file-owned arrays. Compare retained bytes after a large outlier and drop oversize scratch buffers if pooling is later justified.

59. **Can a parsed node ID survive a semantic rebuild?** Oxc can assign dense IDs in visitor order and remap comment owners. The builder warns that detached IDs may then address reused slots. [builder.rs L235-256](https://github.com/oxc-project/oxc/blob/0f34a2a761a35c87abb6b173490665a127e4aab7/crates/oxc_semantic/src/builder.rs#L235-L256)

    Give each handle a build generation. Explicitly try a stale handle after rebuilding the same text at the same document version.

60. **Does every query need random access to every node?** Oxc can use an ancestry stack without materializing its full node store. Its statistics also distinguish estimates from final counts for merged symbols. [builder.rs L235-247](https://github.com/oxc-project/oxc/blob/0f34a2a761a35c87abb6b173490665a127e4aab7/crates/oxc_semantic/src/builder.rs#L235-L247) · [stats.rs L63-94](https://github.com/oxc-project/oxc/blob/0f34a2a761a35c87abb6b173490665a127e4aab7/crates/oxc_semantic/src/stats.rs#L63-L94)

    Make the small declaration index sufficient for outline. Measure retained bodies, scopes and symbol counts when enabling a second query before adding more caches.

## Oxc’s bindings, graph and edits

61. **Which occurrences can introduce a binding?** Oxc uses distinct AST structures for identifier names, references and bindings. The latter two acquire different IDs. [js.rs L190-256](https://github.com/oxc-project/oxc/blob/0f34a2a761a35c87abb6b173490665a127e4aab7/crates/oxc_ast/src/ast/js.rs#L190-L256)

    Model a declaration, a module prefix and a terminal use as separate roles. Clicking the prefix must never select the terminal definition by accident.

62. **When can a forward reference resolve?** Oxc collects unresolved references with the scope where lookup should begin, then walks up after traversal. [unresolved_stack.rs L4-22](https://github.com/oxc-project/oxc/blob/0f34a2a761a35c87abb6b173490665a127e4aab7/crates/oxc_semantic/src/unresolved_stack.rs#L4-L22) · [builder.rs L731-756](https://github.com/oxc-project/oxc/blob/0f34a2a761a35c87abb6b173490665a127e4aab7/crates/oxc_semantic/src/builder.rs#L731-L756)

    Index supported declarations before binding references. Preserve the use’s original scope and enforce Rattle’s own visibility rules for earlier imports and parameters.

63. **Is spelling plus nearest scope enough?** Oxc checks the permitted kinds of symbol before accepting a match. It can also adjust the lookup boundary for parameters. [builder.rs L837-850](https://github.com/oxc-project/oxc/blob/0f34a2a761a35c87abb6b173490665a127e4aab7/crates/oxc_semantic/src/builder.rs#L837-L850) · [builder.rs L875-886](https://github.com/oxc-project/oxc/blob/0f34a2a761a35c87abb6b173490665a127e4aab7/crates/oxc_semantic/src/builder.rs#L875-L886) · [imports/src/lib.rt L61-75](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/tests/prover/imports/src/lib.rt#L61-L75)

    Use Rattle-specific roles for value, module, ghost and generated obligation. Test an ordinary function named like a proof and a parameter hiding an import.

64. **How should definition and references agree?** Oxc sets the reference’s symbol and appends the reference ID to the symbol’s reverse list at the same point. [builder.rs L868-872](https://github.com/oxc-project/oxc/blob/0f34a2a761a35c87abb6b173490665a127e4aab7/crates/oxc_semantic/src/builder.rs#L868-L872) · [scoping.rs L749-759](https://github.com/oxc-project/oxc/blob/0f34a2a761a35c87abb6b173490665a127e4aab7/crates/oxc_semantic/src/scoping.rs#L749-L759)

    Publish both indexes together. For each of the eight reference sites, assert a forward jump to the same primary signature, then reverse lookup with no duplicates.

65. **What gets lost by flattening aliases?** Oxc’s export entry retains the statement, specific entry, module source, incoming name, outgoing name and local name. [module_record.rs L315-357](https://github.com/oxc-project/oxc/blob/0f34a2a761a35c87abb6b173490665a127e4aab7/crates/oxc_linter/src/module_record.rs#L315-L357) · [b/specs/Lib.antt L4](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/tests/programs/separate/b/specs/Lib.antt#L4)

    Keep an origin plus a route through binding sites. Explain why C can see A through B. Apply AnTT’s own rules on local availability of an exported import.

66. **Does a cycle taint every importer?** Oxc labels components per linked graph and distinguishes a chain entering a cycle from the cycle itself. Its traversal is iterative. [module_graph_scc.rs L3-31](https://github.com/oxc-project/oxc/blob/0f34a2a761a35c87abb6b173490665a127e4aab7/crates/oxc_linter/src/module_graph_scc.rs#L3-L31) · [module_graph_scc.rs L131-140](https://github.com/oxc-project/oxc/blob/0f34a2a761a35c87abb6b173490665a127e4aab7/crates/oxc_linter/src/module_graph_scc.rs#L131-L140)

    Start with a bounded path of visited target, module and name triples. Report the cycle once and mark dependent lookups unavailable. Expire results on relink.

67. **How can we test graph bookkeeping cheaply?** Oxc compares its algorithm with independent reachability for all 512 directed three-node graphs, including self-loops. [module_graph_scc.rs L94-129](https://github.com/oxc-project/oxc/blob/0f34a2a761a35c87abb6b173490665a127e4aab7/crates/oxc_linter/src/module_graph_scc.rs#L94-L129)

    Reuse the tiny exhaustive model to test invalidation. Compare each changed provider’s reverse closure with a fresh graph. Keep real visibility and alias fixtures alongside it.

68. **Should every lint visit every node?** Oxc offers per-node, once-per-file and applicability hooks. It can accumulate timing by rule. [rule.rs L40-60](https://github.com/oxc-project/oxc/blob/0f34a2a761a35c87abb6b173490665a127e4aab7/crates/oxc_linter/src/rule.rs#L40-L60) · [timing.rs L54-82](https://github.com/oxc-project/oxc/blob/0f34a2a761a35c87abb6b173490665a127e4aab7/crates/oxc_linter/src/timing.rs#L54-L82)

    Run trivia checks once over leaves. Compare ghost imports once per scope and inspect only contract uses for shadowing. Record visits so tests detect accidental repeated scans.

69. **Does a suggested fix imply permission to apply it?** Oxc distinguishes automatic fixes, suggestions, dangerous edits and LSP ignore actions. [fix.rs L16-50](https://github.com/oxc-project/oxc/blob/0f34a2a761a35c87abb6b173490665a127e4aab7/crates/oxc_linter/src/fixer/fix.rs#L16-L50) · [plan L110-118](https://github.com/denbezrukov/rattle-tools/blob/bb38f67ae6528946059ae0b685ba86a292808b1a/docs/plan.md#L110-L118)

    Store edit eligibility independently of severity. Promoting a ghost warning to an error must never make it auto-fixable.

70. **What happens when edits touch?** Oxc sorts fixes, skips overlaps including adjacency and conditionally reparses under debug assertions. The local plan requires a different conflict policy. [fixer L360-426](https://github.com/oxc-project/oxc/blob/0f34a2a761a35c87abb6b173490665a127e4aab7/crates/oxc_linter/src/fixer/mod.rs#L360-L426) · [fixer L692-714](https://github.com/oxc-project/oxc/blob/0f34a2a761a35c87abb6b173490665a127e4aab7/crates/oxc_linter/src/fixer/mod.rs#L692-L714) · [plan L122-124](https://github.com/denbezrukov/rattle-tools/blob/bb38f67ae6528946059ae0b685ba86a292808b1a/docs/plan.md#L122-L124)

    Merge adjacent compatible trivia deletions, reject a conflicting file batch and verify in release builds. Permute edit order and require identical results.

## Ruff’s diagnostics, fixes and CLI

71. **What should recovery do at the next declaration?** Ruff tracks enclosing list contexts, asserts progress, exits on enclosing elements or terminators and otherwise bumps an unexpected token. [parser L708-758](https://github.com/astral-sh/ruff/blob/01397a117be1973821743ecb44715606de277111/crates/ruff_python_parser/src/parser/mod.rs#L708-L758) · [a/src/lib.rt L15-29](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/tests/programs/separate/a/src/lib.rt#L15-L29)

    Break a balanced expression in `best`. Require a bounded local error while keeping `max` navigable. Separately test an unterminated string where the boundary is uncertain.

72. **Can unsupported constructs share the syntax error bucket?** Ruff stores unsupported version-dependent forms separately from parse errors and suppresses consecutive parser errors at the same start. [parser L643-674](https://github.com/astral-sh/ruff/blob/01397a117be1973821743ecb44715606de277111/crates/ruff_python_parser/src/parser/mod.rs#L643-L674) · [plan L44-52](https://github.com/denbezrukov/rattle-tools/blob/bb38f67ae6528946059ae0b685ba86a292808b1a/docs/plan.md#L44-L52)

    Keep invalid, unsupported and exhausted distinct. Deduplicate recovery noise by cause and range while preserving unrelated findings at the same byte.

73. **What must rollback restore?** Ruff checkpoints tokens, both diagnostic lists, token identity, previous end and recovery context. [parser L927-955](https://github.com/astral-sh/ruff/blob/01397a117be1973821743ecb44715606de277111/crates/ruff_python_parser/src/parser/mod.rs#L927-L955)

    Prefer deterministic parsing. If a probe is unavoidable, compare its fallback result with a direct parse of the fallback, including errors and embedded spans.

74. **Can diagnostics survive a broken file?** Ruff gates AST checks on valid syntax and removes fixes on invalid inputs. It has separate earlier passes. [linter.rs L186-199](https://github.com/astral-sh/ruff/blob/01397a117be1973821743ecb44715606de277111/crates/ruff_linter/src/linter.rs#L186-L199) · [linter.rs L342-358](https://github.com/astral-sh/ruff/blob/01397a117be1973821743ecb44715606de277111/crates/ruff_linter/src/linter.rs#L342-L358)

    Keep trustworthy local observations but mark dependent passes blocked. Return a syntax finding for that cause and guarantee no offered edits on the file.

75. **How mechanical is trailing whitespace?** Ruff scans Unicode whitespace and treats multiline string contents as unsafe, even handling preceding continuations on blank lines. [trailing_whitespace.rs L89-130](https://github.com/astral-sh/ruff/blob/01397a117be1973821743ecb44715606de277111/crates/ruff_linter/src/rules/pycodestyle/rules/trailing_whitespace.rs#L89-L130)

    Restrict Rattle deletion to ASCII spaces and tabs in ordinary trivia. Try visually similar characters, blank lines, comments, macros and contract interiors as separate controls.

76. **Can two disjoint edits interfere?** Ruff tracks identical edits already applied and isolation groups in addition to positional overlap. [fix L60-103](https://github.com/astral-sh/ruff/blob/01397a117be1973821743ecb44715606de277111/crates/ruff_linter/src/fix/mod.rs#L60-L103) · [antt_text.rt L45-57](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/compiler/syntax/src/antt_text.rt#L45-L57)

    Deduplicate equal deletions, keep the triggering diagnostic IDs, and check the whole candidate. A non-overlap test alone cannot protect clause layout.

77. **How many fix passes should a user pay for?** Ruff has a 100-iteration cap for a collection of interacting fixes and reports introduced syntax errors and failure to converge. [linter.rs L361](https://github.com/astral-sh/ruff/blob/01397a117be1973821743ecb44715606de277111/crates/ruff_linter/src/linter.rs#L361) · [linter.rs L598-638](https://github.com/astral-sh/ruff/blob/01397a117be1973821743ecb44715606de277111/crates/ruff_linter/src/linter.rs#L598-L638)

    For the one preview repair, require a single candidate and a no-op verification pass. Reject a second proposed change and retain the original file.

78. **How should formatter examples be judged?** Ruff’s compatibility fixtures check whole-file stability, AST preservation and differences from Black. Range formatting has a separate caveat about changed offsets. [fixtures.rs L86-119](https://github.com/astral-sh/ruff/blob/01397a117be1973821743ecb44715606de277111/crates/ruff_python_formatter/tests/fixtures.rs#L86-L119) · [fixtures.rs L148-173](https://github.com/astral-sh/ruff/blob/01397a117be1973821743ecb44715606de277111/crates/ruff_python_formatter/tests/fixtures.rs#L148-L173)

    Compare successful reference examples by bytes, then independently check protected slices and idempotence. Record refusal separately from a style difference.

79. **Should naming a file explicitly override project policy?** Ruff supports closest-file configuration and a switch to enforce exclusions on direct paths. Its default direct-path behavior bypasses exclusions. [resolver.rs L45-53](https://github.com/astral-sh/ruff/blob/01397a117be1973821743ecb44715606de277111/crates/ruff_workspace/src/resolver.rs#L45-L53) · [configuration.md L405-411](https://github.com/astral-sh/ruff/blob/01397a117be1973821743ecb44715606de277111/docs/configuration.md#L405-L411) · [plan L36](https://github.com/denbezrukov/rattle-tools/blob/bb38f67ae6528946059ae0b685ba86a292808b1a/docs/plan.md#L36)

    Use the nearest settings inside the authorized root. Enforce exclusions even for direct paths. Test an excluded sole input and a mixed directory separately.

80. **What will CI infer from the status?** Ruff uses 0 after a complete automatic repair, 1 for remaining violations and 2 for abnormal termination. The local plan also uses 2 for incomplete required work. [linter.md L735-744](https://github.com/astral-sh/ruff/blob/01397a117be1973821743ecb44715606de277111/docs/linter.md#L735-L744) · [plan L44-52](https://github.com/denbezrukov/rattle-tools/blob/bb38f67ae6528946059ae0b685ba86a292808b1a/docs/plan.md#L44-L52)

    Keep the familiar numbers and emit per-pass reasons in JSON. Test a real finding plus a missing required file together. Return 2 and preserve both facts.

## ty’s project queries and both servers in the Ruff repository

81. **How small should a dependency be?** ty exposes per-scope place tables and use-definition maps so a changed file index need not invalidate every dependent query. [ty_python_core L94-116](https://github.com/astral-sh/ruff/blob/01397a117be1973821743ecb44715606de277111/crates/ty_python_core/src/lib.rs#L94-L116)

    Start with separate revisions for locations, exported bindings and body facts. Treat equal exports with moved spans as a location update. Profile before adopting Salsa.

82. **Can we copy a fixed cache size?** Ruff’s database documents that its 200-module eviction capacity was a guess. Retrieving deferred tokens may require reparsing. [parsed.rs L20-45](https://github.com/astral-sh/ruff/blob/01397a117be1973821743ecb44715606de277111/crates/ruff_db/src/parsed.rs#L20-L45)

    Keep open source text authoritative. Evict closed bodies before compact export summaries. Count reparses and retained bytes on repeated open, edit and close cycles.

83. **What invalidates an unsuccessful lookup?** ty tests a missing module appearing and a successful lookup becoming invalid after deletion. Separate tests check the influence of search priority. [resolve.rs L3087-3136](https://github.com/astral-sh/ruff/blob/01397a117be1973821743ecb44715606de277111/crates/ty_module_resolver/src/resolve.rs#L3087-L3136) · [resolve.rs L3191-3239](https://github.com/astral-sh/ruff/blob/01397a117be1973821743ecb44715606de277111/crates/ty_module_resolver/src/resolve.rs#L3191-L3239) · [rules.bzl L374-381](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/bazel/rules.bzl#L374-L381)

    Record candidates, directory generation and target settings even for no result. Adding a second Rattle root candidate should cause ambiguity where the rules require it.

84. **Is an open-buffer search complete?** ty starts locally and searches project files for eligible targets. It uses a cheap candidate matcher before semantic work. [references.rs L151-207](https://github.com/astral-sh/ruff/blob/01397a117be1973821743ecb44715606de277111/crates/ty_ide/src/references.rs#L151-L207) · [imports/src/lib.rt L55-59](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/tests/prover/imports/src/lib.rt#L55-L59)

    Start with a fresh scan of all selected files as the correctness baseline. Any later prefilter must include renamed imports such as bound, which hide the original spelling.

85. **Should references to an alias and references to its origin be identical?** A ty regression expects an explicit alias search to find the alias declaration and its use while excluding uses in the origin module. [find_references.rs L1903-1936](https://github.com/astral-sh/ruff/blob/01397a117be1973821743ecb44715606de277111/crates/ty_ide/src/find_references.rs#L1903-L1936) · [plan L181-195](https://github.com/denbezrukov/rattle-tools/blob/bb38f67ae6528946059ae0b685ba86a292808b1a/docs/plan.md#L181-L195)

    Propose local results when starting on an explicit alias, plus navigation to the origin. Test the original’s broader usages independently. Keep the unaliased B re-export in A’s reverse set.

86. **What should completion infer from a partial expression?** ty tests a cursor before a following dot as well as incomplete strings where completion is suppressed. [completion.rs L5896-5920](https://github.com/astral-sh/ruff/blob/01397a117be1973821743ecb44715606de277111/crates/ty_ide/src/completion.rs#L5896-L5920) · [completion.rs L7376-7393](https://github.com/astral-sh/ruff/blob/01397a117be1973821743ecb44715606de277111/crates/ty_ide/src/completion.rs#L7376-L7393) · [plan L82](https://github.com/denbezrukov/rattle-tools/blob/bb38f67ae6528946059ae0b685ba86a292808b1a/docs/plan.md#L82)

    Distinguish a caret after `specs.` immediately before a closing brace from a click on the brace. Return public members only in code and suppress them inside strings and comments.

87. **How do we prove overlay ownership?** A ty server test goes from a closed file on disk to unsaved content, close, external change, deletion and recreation, checking hover at each step. [closed_documents.rs L121-173](https://github.com/astral-sh/ruff/blob/01397a117be1973821743ecb44715606de277111/crates/ty_server/tests/e2e/closed_documents.rs#L121-L173)

    Run that sequence with the provider as the changing file and A as the queried file. Add a close before the disk watcher event and verify the current disk state immediately.

88. **Does the outer version always change with the answer?** ty’s notebook code combines cell revisions with the outer version because some cell changes reuse that version. [system.rs L359-385](https://github.com/astral-sh/ruff/blob/01397a117be1973821743ecb44715606de277111/crates/ty_server/src/system.rs#L359-L385)

    For a Rattle caller, include the provider revision and target generation in the request snapshot. Recheck before publication even if the caller’s version is unchanged.

89. **Does a protocol type guarantee a guarded edit?** Ruff’s edit tracker supports document changes, yet the inspected path takes a version and emits `version: None` with a notebook-related TODO. [edit.rs L135-158](https://github.com/astral-sh/ruff/blob/01397a117be1973821743ecb44715606de277111/crates/ruff_server/src/edit.rs#L135-L158) · [plan L124](https://github.com/denbezrukov/rattle-tools/blob/bb38f67ae6528946059ae0b685ba86a292808b1a/docs/plan.md#L124)

    Inspect serialized edits, then delay them behind typing in each real client. Require actual version guards for automatic actions. Treat formatting responses separately.

90. **Which completion timing matters?** ty’s benchmark measures an initial request and a repeated average against a prepared database. Its setup also runs a project synchronization command. [main.rs L76-91](https://github.com/astral-sh/ruff/blob/01397a117be1973821743ecb44715606de277111/crates/ty_completion_bench/src/main.rs#L76-L91) · [main.rs L101-116](https://github.com/astral-sh/ruff/blob/01397a117be1973821743ecb44715606de277111/crates/ty_completion_bench/src/main.rs#L101-L116) · [plan L201-203](https://github.com/denbezrukov/rattle-tools/blob/bb38f67ae6528946059ae0b685ba86a292808b1a/docs/plan.md#L201-L203)

    Time the library independently from end-to-end LSP. Include queueing in editor p95, verify answers first and use a pre-staged offline fixture with no project execution.

## Decisions after comparing the five repositories

91. **How much of upstream resolution belongs in the first build?** Rattle already separates header definitions, per-body scopes and exported interfaces. Even its plain-function update path excludes async, const, nested items and other cases. [resolve/src/lib.rt L4-11](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/compiler/resolve/src/lib.rt#L4-L11) · [update.rt L4-9](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/compiler/resolve/src/update.rt#L4-L9) · [a/src/lib.rt L58-67](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/tests/programs/separate/a/src/lib.rt#L58-L67)

    Adopt the split and rebuild a file conservatively at first. Measure incremental body reuse against the real async function and generic trait example before optimizing it.

92. **Can stable line and column imply stable bytes?** Replaying ten independent upstream edits over ten sites moved nine byte offsets and three line/UTF-16 positions. Six offsets changed while the protocol position stayed equal. [edits.sh L6-25](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/tests/programs/separate/edits.sh#L6-L25) · [study.sh L39-60](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/tests/programs/separate/study.sh#L39-L60)

    Rebuild or rebase locations on each text revision even when visible coordinates are unchanged. Keep a regression case where an earlier line grows without adding a newline.

93. **Would direct dependents suffice?** In a separate reachability model, direct refresh missed a caller in 384 of 1,536 provider changes across all three-node graphs. Transitive traversal matched enumerated paths every time. [module_graph_scc.rs L94-129](https://github.com/oxc-project/oxc/blob/0f34a2a761a35c87abb6b173490665a127e4aab7/crates/oxc_linter/src/module_graph_scc.rs#L94-L129) · [c/specs/Lib.antt L4-13](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/tests/programs/separate/c/specs/Lib.antt#L4-L13)

    Walk reverse dependencies to a fixed point with a visited set. Validate the real case by deleting A’s export, observing B and C, then restoring it. The model says nothing about language visibility.

94. **Which incremental behavior is worth copying first?** Rattle records reads and stops propagation on equal results. AnTT compares fresh and cached analysis for edited files, direct importers and indirect importers. [engine/src/lib.rt L4-19](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/compiler/engine/src/lib.rt#L4-L19) · [incremental_oracle.rs L4-19](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/antt/crates/antt/tests/incremental_oracle.rs#L4-L19)

    Build the fresh comparison first. Match locations, certainty, coverage and diagnostics after every edit. Only then count avoided work as a win.

95. **Which line index fits the protocol contract?** The AnTT server’s inspected index starts lines after LF. Oxc’s LSP tests count lone CR and CRLF as breaks, keep U+2028 and U+2029 in a line and address the CRLF interior explicitly. [position.rs L15-23](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/antt/crates/antt-lsp/src/position.rs#L15-L23) · [position.rs L120-150](https://github.com/oxc-project/oxc/blob/0f34a2a761a35c87abb6b173490665a127e4aab7/crates/oxc_language_server/src/position.rs#L120-L150) · [plan L104](https://github.com/denbezrukov/rattle-tools/blob/bb38f67ae6528946059ae0b685ba86a292808b1a/docs/plan.md#L104)

    Use the latter line rules. Reject edits splitting a scalar, surrogate pair or CRLF. Share the conversion vectors with any future Rattle implementation.

96. **How should the API represent uncertainty and origin?** AnTT’s analysis distinguishes multiple definition candidates, source provenance and glob contribution. It can return an empty successful list or no information about a glob. [antt-ide L326-354](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/antt/crates/antt-ide/src/lib.rs#L326-L354) · [plan L98-100](https://github.com/denbezrukov/rattle-tools/blob/bb38f67ae6528946059ae0b685ba86a292808b1a/docs/plan.md#L98-L100)

    Keep binding, related proof and generated origin as separate relations. Carry confidence and search coverage independently, so an exact local jump can coexist with an incomplete usage search.

97. **Is expanding a wildcard just listing children?** AnTT constrains glob targets and lets explicit names cover or join rows. An upstream regression changes what a glob brings by adding an instance in a child. [packaging.md L84-101](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/antt/docs/packaging.md#L84-L101) · [instances.rs L1781-1801](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/antt/crates/antt-elab/src/tests/instances.rs#L1781-L1801)

    Model named exports first. Record unknown providers for unsupported globs and recheck when child exports change. Never expand a directory listing into completions.

98. **Which transport is the smallest reasonable experiment?** Biome and Oxc use tower-lsp-server. Ruff and ty depend on lsp-server and typed messages. Upstream AnTT handles a small subset with JSON values and inline analysis. [biome_lsp/Cargo.toml L40-44](https://github.com/biomejs/biome/blob/1309b6fdd848942c59d758e2b764f63974d38691/crates/biome_lsp/Cargo.toml#L40-L44) · [oxc_language_server/Cargo.toml L30-33](https://github.com/oxc-project/oxc/blob/0f34a2a761a35c87abb6b173490665a127e4aab7/crates/oxc_language_server/Cargo.toml#L30-L33) · [ruff/Cargo.toml L158-159](https://github.com/astral-sh/ruff/blob/01397a117be1973821743ecb44715606de277111/Cargo.toml#L158-L159) · [antt-lsp L13-18](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/antt/crates/antt-lsp/src/lib.rs#L13-L18)

    Try a typed stdio loop in the host, one queue for ordered updates and cancellable reads of snapshots. Select dependency versions after a transcript proves ordering, cancellation and clean shutdown.

99. **What should the first editor experiment buy?** There is a generated AnTT TextMate grammar and a Tree-sitter grammar with separate build requirements. The local release goal requires three editors to share live documents within each workspace. [antt.tmLanguage.json L1-17](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/antt/editors/antt.tmLanguage.json#L1-L17) · [tree-sitter L3-19](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/antt/editors/tree-sitter/README.md#L3-L19) · [plan L128-140](https://github.com/denbezrukov/rattle-tools/blob/bb38f67ae6528946059ae0b685ba86a292808b1a/docs/plan.md#L128-L140)

    Test the available grammars with the same boundary fixtures before writing replacements. Start the session-sharing test in all three clients early and keep packaging evidence separate.

100. **What should we build first and what would disprove it?** A’s real caller and provider expose the hard handoff in two files. B adds forwarding and C adds an indirect reader. Upstream also measures what reruns across exactly this chain. [rattle-tools L7-11](https://github.com/denbezrukov/rattle-tools/blob/bb38f67ae6528946059ae0b685ba86a292808b1a/README.md#L7-L11) · [a/src/lib.rt L23-29](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/tests/programs/separate/a/src/lib.rt#L23-L29) · [a/specs/Lib.antt L8-9](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/tests/programs/separate/a/specs/Lib.antt#L8-L9) · [reruns/main.rt L55-70](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/compiler/driver/tests/reruns/src/main.rt#L55-L70)

     First require a correct jump, removal, restoration and delayed response on A without saving. If that fails, fix document ownership before adding more tools. Then require the full reverse set across A, B and C.
