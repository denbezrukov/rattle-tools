# Factory review and corrections

**20 December 2026 · 100 passes on the proposed factory.** Start with the [revised design](../superpowers/specs/2026-12-20-factory-design.md). The design keeps human merge approval, limits the initial rollout to one implementer and moves the first tests of the factory into real product work.

**Verdict.** Rehearse locally. Withhold unattended publication. The strongest evidence against the earlier proposal was that the existing replay accepted 100 incorrect navigation links with valid spellings. Additional workers would have produced more results for the same weak check. The replay now rejects those inputs. The isolation and approval controls still need demonstrations in their actual environment.

Each numbered pass challenges one assumption, records the correction and specifies the observation that would distinguish it from the previous behavior. The ten sections follow the order of the review. The rows document the reasoning behind the shorter pilot design.

- **Model** denotes a calculation on the [20 planned tasks](../superpowers/plans/2026-12-20-live-contract-navigation.md). It makes no prediction about actual throughput.
- **Replay** denotes a result reproduced with the pinned research inputs. The 100 deliberately wrong navigation links are a separate experiment.
- **Design** denotes a worked counterexample. Its correction is in the proposal or task plan. Check it in the pilot before claiming enforcement.

## Scope and staffing

[Design changes](../superpowers/specs/2026-12-20-factory-design.md#scope-and-alternatives) · [Task order](../superpowers/plans/2026-12-20-live-contract-navigation.md#work-order-and-ownership) · [Agate test worker](https://github.com/strongdm/agate/blob/ea95448fb317933001362f013d4e8eafea817905/internal/agent/dummy.go#L10-L32)

| Pass | Failure exposed | Correction and check |
|---|---|---|
| 01 · Design | The factory can ship while navigation never works. | Give M0 a finite exit. Its next deliverable is the real fixture for task 01. |
| 02 · Design | Every external project contributes another mandatory subsystem. | Keep one workflow. A pilot must run without a daemon, database or dashboard. |
| 03 · Design | A Codex-specific transcript becomes the only evidence. | Use ordinary commands, revisions and expected results. A human must be able to repeat the checks. |
| 04 · Model | Treating all three pilot tasks as immediately ready wastes worker slots. | Compute readiness from prerequisites. Only 01 is eligible at the start. |
| 05 · Model | Two workers appear essential when approvals take no time. | Treat the 20 versus 14 step result as an optimistic case. Include one serialized approval queue. |
| 06 · Model | Faster code generation can leave review as the bottleneck. | With approvals as long as implementation, the minimum is 30 steps for one through four workers. Start with one. |
| 07 · Model | A permanent one-worker limit ignores faster review. | At half a step per approval, one worker takes 25 steps and two take 21.5. Permit a measured trial. |
| 08 · Model | A third worker is assumed to have constant work. | With no approval delay, two and three both need 14 steps for equal tasks. Do not reserve a third slot. |
| 09 · Model | The same conclusion is applied to longer editor work. | Triple the duration of tasks 16–18. With unit approvals, two take 32 steps and three take 31. Reassess with real timings. |
| 10 · Model | The peak ready count is treated as normal demand. | Of 45 valid completed sets, only the set 01–15 unlocks four tasks together. Track ready work over time. |

**Model assumptions.** Count one implementation step per task unless specified. Each task has one human review after implementation. A single reviewer can overlap other implementation work. Dependents wait until approval, with zero additional merge delay. At each time step enumerate feasible starts, continue work already in progress and minimize time to approval of all tasks. Checking all 2²⁰ task subsets gives 45 sets closed under prerequisites. These are optimistic minima. The model excludes CI, agent review, shared files, rebasing and interruptions.

**Order matters.** With equal implementation and review durations, choosing the lowest task number and reviewing in arrival order takes 32 steps for any of the four staffing levels. Preferring the longest remaining dependency chain, with lower numbers breaking ties, takes 30. After 01, this favors 03 over 02. Use that preference only for otherwise eligible work. With three implementers and longer editor tasks, the same preference takes 32 steps against the minimum of 31. It is a heuristic.

Run `python3 docs/research/staffing.py` from the repository root to [repeat the comparison](staffing.py). The script reads the 20 **Needs** lists, unchanged from `ecf1985`. The ordered trials fill available slots, review in arrival order and break simultaneous arrivals using the same task preference. The [small examples](test_staffing.py) check these assumptions by hand.

## Assignment and recovery

[Design changes](../superpowers/specs/2026-12-20-factory-design.md#starting-work) · [Symphony dispatch](https://github.com/openai/symphony/blob/be10a1b79df723d6d7612b5651c8522704dafb2e/elixir/lib/symphony_elixir/orchestrator.ex#L816-L831) · [Anthropic regression checks](https://github.com/anthropics/claude-quickstarts/blob/9089c6a3c9cee90dcc882aacad5a7b79589d890d/autonomous-coding/prompts/coding_prompt.md#L46-L74) · [Attractor checkpoints](https://github.com/strongdm/attractor/blob/fb57a55ed97372a27ac90102f436947e29f48426/attractor-spec.md#L46-L50)

| Pass | Failure exposed | Correction and check |
|---|---|---|
| 11 · Design | A new issue label silently expands the approved backlog. | Bind scope to a plan revision and approval. A label alone cannot authorize an added task. |
| 12 · Design | An open dependency PR is mistaken for integrated code. | Check the merged base. Task 02 waits for 01 even after its CI turns green. |
| 13 · Design | A missing task ID is treated as completed. | Block the dependent and report the missing ID. Unrelated approved work may continue. |
| 14 · Design | A circular dependency produces a silent idle loop. | Report the cycle and leave its tasks blocked until the plan is corrected. |
| 15 · Design | Duplicate delivery starts two workers. | Serialize claims and retain the existing owner. Delivering the same task twice creates one assignment. |
| 16 · Design | A restart forgets an open PR and creates a second one. | Reconcile task, branch and PR before resuming. Attach the next attempt to the existing work. |
| 17 · Design | A replaced worker publishes after the replacement starts. | Record the current assignment and recheck it at publication. Preserve only the retired worker’s local patch. |
| 18 · Design | A withdrawal races with a successful check. | Recheck authorization before remote writes. A successful test never restores withdrawn permission. |
| 19 · Design | Tasks 02 and 03 name different modules but share `lib.rs`. | Include registration files in scope. Integrate overlapping edits serially and retest the second change. |
| 20 · Design | The next worker trusts a prose summary and skips a broken baseline. | Hand off exact revisions, commands and open findings. Reproduce the baseline before resuming. |

## Authority and isolation

[Design changes](../superpowers/specs/2026-12-20-factory-design.md#authority-and-isolation) · [GitHub job isolation](https://github.com/github/docs/blob/92b5c4d58ad626ce9babb7aef4e37f687f76f1ca/content/actions/reference/security/secure-use.md#L109-L123)

| Pass | Failure exposed | Correction and check |
|---|---|---|
| 21 · Design | A worktree shares credentials with its parent process. | Run candidate builds without write credentials. The workspace must have no publication authority. |
| 22 · Design | A dependency fetch quietly becomes a product runtime requirement. | Prepare tools and pinned dependencies separately. Verify installed navigation with the network disconnected. |
| 23 · Design | A warm writable cache hides undeclared inputs. | Isolate candidate caches. Compare the fixture against a clean start from the recorded inputs. |
| 24 · Design | A copied issue or test log changes the instructions for a privileged job. | Treat it as data. The job accepts a limited result record and never runs supplied commands. |
| 25 · Design | A lockfile edit introduces an unreviewed external crate. | Compare resolved dependencies including transitive features. Obtain human approval for additions. |
| 26 · Design | An internal refactor becomes a public API redesign. | Check the task’s agreed interfaces. Move an incompatible change into an explicit decision before work continues. |
| 27 · Design | A convenient cleanup affects unrelated packages. | Compare the whole diff to approved paths and intent. Move incidental cleanup to a separate proposal. |
| 28 · Design | The same PR changes both implementation and the expected result. | Apply base policy. A revised expectation needs its own review, then a fresh product run. |
| 29 · Design | Ownership or workflow configuration is left outside the protected set. | Include the rules that choose the verifier. A candidate cannot select its own reporting authority. |
| 30 · Design | Repository reproducibility is interpreted as committing secrets. | Check in setup instructions and permission names only. Remove sensitive content from evidence. |

## Evidence and acceptance

[Design changes](../superpowers/specs/2026-12-20-factory-design.md#evidence-and-acceptance) · [GitHub check states](https://github.com/github/docs/blob/92b5c4d58ad626ce9babb7aef4e37f687f76f1ca/content/repositories/configuring-branches-and-merges-in-your-repository/managing-protected-branches/about-protected-branches.md#L93-L109) · [Ruff aggregation](https://github.com/astral-sh/ruff/blob/01397a117be1973821743ecb44715606de277111/.github/workflows/ci.yaml#L1783-L1814) · [Biome suite selection](https://github.com/biomejs/biome/blob/1309b6fdd848942c59d758e2b764f63974d38691/.github/workflows/parser_conformance.yml#L121-L158) · [Oxc checks by PR](https://github.com/oxc-project/oxc/blob/0f34a2a761a35c87abb6b173490665a127e4aab7/.github/workflows/ci.yml#L3-L32)

| Pass | Failure exposed | Correction and check |
|---|---|---|
| 31 · Design | A missing executable is mistaken for a failing behavior test. | Record the failure cause. Missing tools block the run and earn no test-first credit. |
| 32 · Design | A test fails for a typo and later passes after renaming it. | Compare the intended behavior, named case and observed cause on both runs. |
| 33 · Design | A test filter matches nothing and exits zero. | Require execution of each named case. A zero-test result cannot pass. |
| 34 · Design | A worker reports that tests passed without an independent run. | Accept results only from the authorized verifier. Keep the worker log as context. |
| 35 · Design | A skipped or neutral GitHub job satisfies branch protection. | Match a trusted list to completed checks. No explicit pass means no acceptance. |
| 36 · Design | A missing matrix entry disappears from an aggregate. | Start with expected entries. A missing required client remains untested. |
| 37 · Design | An explicit scope exclusion is confused with a failure. | Declare exclusions before the run. A core-only task can pass without an editor check. |
| 38 · Design | A cancellation hides an earlier failed assertion. | Preserve both observations. The canceled retry cannot erase the failure. |
| 39 · Design | A pass for an older base is attributed to the latest candidate. | Match base, head, integrated revision, policy, fixture set and attempt. Reject mismatches. |
| 40 · Design | Passing local checks mask an unreadable evidence attachment. | Require accessible, attributable results at review time. Rerun if the evidence cannot be recovered. |

## Fixture integrity

[Design changes](../superpowers/specs/2026-12-20-factory-design.md#fixture-integrity) · [Checker](replay.py) · [Tests](test_replay.py) · [Reproduction](README.md#measurements-and-reproduction) · [AttractorBench conformance](https://github.com/strongdm/attractorbench/blob/cb5797e3d450e0603b486e3d8a6909f0b9560e3b/README.md#L5-L20)

| Pass | Failure exposed | Correction and check |
|---|---|---|
| 41 · Replay | Independently valid spans can describe the wrong relationship. | Compare the complete source, relation and target. Reject all 72 substitutions of another reviewed destination. |
| 42 · Replay | The same count of definitions and proofs survives a label swap. | Bind each relation to its source. Reject all 20 ways to exchange one definition and one proof label. |
| 43 · Replay | A jump to the defining equation spells `larger` correctly. | Require the primary signature. Reject all five redirects from byte 161 to 190. |
| 44 · Replay | A line-only check accepts the `x` inside `max`. | Require the parameter column on line 25. Reject byte 687 in place of 689. |
| 45 · Replay | Two theorem names recur inside longer names on their own declaration lines. | Verify the selected head of each proof. Reject bytes 575 and 737 in place of 556 and 707. |
| 46 · Replay | A source change turns the `max` call into a jump from its own declaration. | Match the reviewed source as well as the target. Reject the self-link. |
| 47 · Replay | The role of the signature can change without altering a coordinate. | Compare all ten reviewed roles with the plan. Relabeling the signature fails. |
| 48 · Replay | Unknown columns and extra trailing values are silently ignored. | Validate the named schema and each row’s shape. Both malformed variants fail. |
| 49 · Replay | An initial fix accidentally makes column order mandatory. | Match names independently of order. Reversing the fields and their values succeeds. |
| 50 · Replay | Comparing rows by ordinal would reject a harmless reorder. | Consume each expected link once by identity. The valid original and reversed rows both succeed. |

**Before and after.** The checker at `ecf1985` accepted all 100 incorrect links in passes 41–45 and all four other corruptions in 46–48. The revised checker rejects all 104 and accepts the three valid inputs. The 72 substitutions include crossings between the alias, imported name and shadowing parameter. These experiments test a fixed set of examples. They cannot establish general name resolution.

## Independent review and repairs

[Design changes](../superpowers/specs/2026-12-20-factory-design.md#review-and-repair) · [Separate review verdicts](https://github.com/obra/superpowers/blob/522986dabe61efd8bee711a6ffe30df679cf6195/skills/subagent-driven-development/task-reviewer-prompt.md#L3-L35) · [Stale feedback tests](https://github.com/OrchestratorInc/agent-orchestrator/blob/987eaad9f08dfe61bfa6a92448da6cc465e27141/backend/internal/lifecycle/nudge_revalidate_test.go#L77-L115)

| Pass | Failure exposed | Correction and check |
|---|---|---|
| 51 · Design | A reviewer starts from the author’s conclusion and repeats it. | Independently compare the diff to the approved requirement before reading the rationale. |
| 52 · Design | The reviewer fixes a defect and approves the resulting code. | Their contribution makes them an author. Obtain an independent review of the revised candidate. |
| 53 · Design | A clean implementation omits a requested behavior. | Separate compliance from quality. A positive maintainability verdict cannot close a missing requirement. |
| 54 · Design | An agent infers editor behavior from an isolated library diff. | Name the missing client observation and its owner. Keep the claim open until directly exercised. |
| 55 · Design | Disagreement over semantics burns all retries. | Escalate a disputed requirement before repair. Resume only against clarified acceptance criteria. |
| 56 · Design | Cosmetic suggestions restart a passing task. | Record nonblocking findings separately. They do not consume the repair budget. |
| 57 · Design | Ten failing jobs count as ten repairs. | Count a revised candidate once after evaluation. The initial result starts at zero repairs. |
| 58 · Design | Duplicate CI feedback repeats a repair already delivered. | Match the current attempt and finding IDs. Ignore resolved feedback and duplicate events. |
| 59 · Design | An unavailable runner triggers code rewrites or an endless wait. | Suspend code attempts, keep the time budget running and escalate at its limit. |
| 60 · Design | A replacement worker resets a three-failure history. | Persist failed cycles on the task. Reassignment cannot start a fourth repair without a human decision. |

## Publication and approval

[Design changes](../superpowers/specs/2026-12-20-factory-design.md#publication-and-approval) · [Scoped publication](https://github.com/github/gh-aw/blob/efdf771a0edf583626c4676435536d26a3e5a40c/docs/src/content/docs/reference/safe-outputs.md#L8-L14) · [Changed head test](https://github.com/gastownhall/gastown/blob/c781c1204077a55db0f0a5413293d518ca69ee43/internal/refinery/engineer_pr_merge_test.go#L225-L254) · [Attractor timeout defaults](https://github.com/strongdm/attractor/blob/fb57a55ed97372a27ac90102f436947e29f48426/attractor-spec.md#L750-L762)

| Pass | Failure exposed | Correction and check |
|---|---|---|
| 61 · Design | Requiring PR-only checks before opening a PR deadlocks delivery. | Permit an authorized draft first. Keep it blocked from merge while checks run. |
| 62 · Design | Publication to the wrong fork or branch uses an otherwise valid patch. | Verify repository, target, task branch and head against the assignment. Reject any mismatch. |
| 63 · Design | The PR request succeeds remotely but the response is lost. | Look up existing work by repository, branch and task before retrying. Do not duplicate the PR. |
| 64 · Design | A worker holds the publisher’s write privileges. | Separate credentials. Demonstrate that a worker cannot publish before enabling unattended writes. |
| 65 · Design | A publisher that can open a PR can also merge or bypass policy. | Verify actual restrictions including bypasses. If separation cannot be demonstrated, continue manually. |
| 66 · Design | A milestone approval or a bot verdict is mistaken for merge permission. | Require a designated human review of this change. Timeout and silence leave it pending. |
| 67 · Design | A single account authors and approves the PR. | Keep author and approver distinct. Leave a patch or draft when no eligible reviewer is available. |
| 68 · Design | The branch advances between approval and merge. | Require an exact current head at handoff and merge. The new head needs fresh evidence and review. |
| 69 · Design | The base advances while the PR head stays fixed. | Recheck integration. Require fresh human approval when the reviewed diff changes. |
| 70 · Design | A closed PR is counted as a merge, or a squash hides the original SHA. | Verify actual integration and record the resulting commit. Closing without merging leaves dependencies waiting. |

## Product behavior

[Milestone checkpoints](../superpowers/specs/2026-12-20-factory-design.md#milestone-checkpoints) · [Named fixture cases](../superpowers/plans/2026-12-20-live-contract-navigation.md#fixture-contract) · [Validation workers](https://github.com/Factory-AI/factory/blob/712696a1010f2b9e6ceb4f764d03eff4584624b2/docs/features/missions/planning.mdx#L13-L28)

| Pass | Failure exposed | Correction and check |
|---|---|---|
| 71 · Design | Task 01 supplies both the new fixture and its expected bytes. | Pin the two upstream blob IDs before product work. Reject an edited fixture with a matching worker-authored snapshot. |
| 72 · Design | ASCII cases hide a conversion between byte and UTF-16 columns. | Require byte 740 at (25, 29) and byte 765 after CRLF conversion. A wire column of 31 fails. |
| 73 · Design | A lexer silently discards final trivia. | Reconstruct the original bytes including a final comment with no newline. Remove one leaf as a negative control. |
| 74 · Design | Passing the first three tasks is reported as successful navigation. | Stop the claim at spans, positions and tokens. Task 08 is the first integrated jump. |
| 75 · Design | A lookup returns the known location for every spelling. | Move the declaration and separately rename it. Both calls must follow the correct new target. |
| 76 · Design | An unreadable provider triggers two false missing-member findings. | Compare unavailable input with a complete empty table. Require incomplete coverage only in the former and two confirmed misses in the latter. |
| 77 · Design | A broken argument consumes the next declaration. | Require a single error on the comma and a correct jump from the later contract at its shifted offset. |
| 78 · Design | The caller’s version stays fixed across a provider change. | Include both files in freshness checks. Release an earlier result after undo and require no stale diagnostics. |
| 79 · Design | Reopening a document reuses version 1. | Change the open generation. Reject a result from the prior open even if the bytes match. |
| 80 · Design | CLI and editor results are compared across different contents. | During an unsaved deletion, expect disk exit 0. Check a temporary copy with the edited bytes for exit 1. |

## Qualification and evidence lifetime

[Language server](../superpowers/plans/2026-12-20-live-contract-navigation.md#language-server) · [Editor acceptance](../superpowers/plans/2026-12-20-live-contract-navigation.md#local-editors) · [Sign-off](../superpowers/plans/2026-12-20-live-contract-navigation.md#measurements-and-sign-off)

| Pass | Failure exposed | Correction and check |
|---|---|---|
| 81 · Design | A worker barrier is presented as proof of client safety. | Test the server’s discard decision separately from a completed reply delayed in transit to the editor. |
| 82 · Design | A client that never offers completion appears safe under delay. | First accept an immediate insertion. Only then verify that typing `other` prevents a stale insertion. |
| 83 · Design | The editor starts separate servers for the two languages. | Open each language first in a fresh session. Require one server and live updates across both documents. |
| 84 · Design | Restart silently loses unsaved specification changes. | Restart with the edit still open. Require replay of current overlays before accepting navigation results. |
| 85 · Design | Closing a buffer waits for a watcher event. | Reread disk on close and observe diagnostic clearing before any watcher. Keep another window independent. |
| 86 · Design | A transcript substitutes for an unavailable editor. | Retain three distinct client rows on Apple Silicon. One missing row keeps task 20 open. |
| 87 · Design | Measurements reward fast stale results. | Verify revision and expected result first. Count wrong and missing samples separately and fail an incomplete trial. |
| 88 · Design | A benchmark or client run belongs to an earlier revision. | Use one fixed product revision for qualification. Repeat the affected evidence after product changes. |
| 89 · Design | Committing test evidence changes the very revision being qualified. | Record the tested commit first. Link it from a separately reviewed evidence change and verify that only evidence changed. |
| 90 · Design | Local development builds imply public preview coverage. | Preserve the separate nine-cell release matrix. Three local runs cannot certify other hosts or distributed packages. |

## Final review and rollback

[Expansion criteria](../superpowers/specs/2026-12-20-factory-design.md#expansion-and-rollback) · [Task dependencies](../superpowers/plans/2026-12-20-live-contract-navigation.md#work-order-and-ownership)

| Pass | Failure exposed | Correction and check |
|---|---|---|
| 91 · Design | Independent review found a bootstrap conflict. Tasks 01, 02, 10 and 15 introduce new fixtures. | The same PR may materialize already approved facts under independent comparison. A new expected behavior must land separately before reliance. |
| 92 · Design | Independent review found an accidental scheduling barrier at 01–03. | Keep direct prerequisites authoritative. With 01 and 03 merged, 04 and 06 are eligible while 02 is outstanding. Delay expansion until all three pilot results exist. |
| 93 · Design | M0 demands Cargo tests before task 01 creates a workspace. | Use the Python replay, Git objects and handoff rehearsal first. Activate Cargo checks when their targets exist. |
| 94 · Design | A proposed branch rule is recorded as active without observation. | Distinguish manual, demonstrated and unavailable controls. Leave automated publishing disabled until a denied write is demonstrated safely. |
| 95 · Design | An empty approval, spending limit or time limit turns into unlimited work. | Record the grant and effective limits before starting. If any required limit is unknown, withhold unattended execution. |
| 96 · Design | All tasks close quickly but human review effort doubles. | Compare human minutes and time to an accepted change against a serial baseline. Issue counts cannot justify expansion. |
| 97 · Design | Unavailable cost data becomes zero and the trial looks cheap. | Mark missing measurements unknown. Require comparable observations before retaining added capacity. |
| 98 · Design | A flaky test turns green after enough retries. | Preserve the failure and require an explanation or reproduction. An unexplained pass cannot close a correctness finding. |
| 99 · Design | A false pass is corrected only for the latest PR. | Suspend the affected route. Identify earlier changes since the last trusted run and recheck affected results. |
| 100 · Design | The disabled factory can silently restart after a policy patch. | Require a separate reviewed correction, repeat the failed control and a valid control, then record human authorization before resuming. |

**Remaining limits.** The staffing model and fixture experiments do not establish worker productivity, operational isolation, GitHub enforcement, actual editor behavior or product performance. The draft keeps those claims open until observed. No factory service or production integration was run for this review.
