# M0 qualification record

**20 December 2026 · Local checks passed. Human acceptance is open.** The pilot exercised assignments in disposable repositories. The trials used synthetic identities, grants, approvals and spending. All push tests ran against a temporary local receiver.

| Input | Tested value |
|---|---|
| Starting point on `main` | `a213ae4573390d9650ac23770354e5a6c2b28471` |
| Candidate containing the corrected controls | `01b1bf2f969ad4c97ecf09580dba946b77b0c132` |
| Rattle revision | `3237c1496bb7566637d2bacf51c67d8c984d4e56` |
| `a/src/lib.rt` | `c036b08b5dd022f51c2407de0084afdebe561ef9` |
| `a/specs/Lib.antt` | `40da35cf50d32c965fb98c8b64a2a478716e3cf9` |
| Local environment | Linux x86_64, Python 3.12.14, Git 2.56.1, actionlint 1.7.12 |
| Responsible maintainer for acceptance | `@denbezrukov` under the proposed [ownership rule](../../.github/CODEOWNERS) |

The [plan](../superpowers/plans/2026-12-20-factory-pilot.md) separates implementation from qualification. To repeat the run, use a clean checkout of the candidate above and prepare `RATTLE_CHECKOUT` as described in the [runbook](README.md#repeat-the-rehearsal). This record was added afterwards.

## Local observations

| Command | Required and observed |
|---|---|
| `python3 -I -B -m unittest discover -s tools/m0 -v` | 54 of 54 guardrail tests passed without skips. |
| `python3 -I -B tools/m0 verify "$RATTLE_CHECKOUT"` | Both pinned blobs matched. All 12 research tests and all [54 named guardrail tests](../../tools/m0/required-tests.txt) passed exactly once in this run. |
| `python3 -I -B tools/m0 rehearse "$RATTLE_CHECKOUT"` | All 14 outcomes below matched. The process exited successfully. |
| `actionlint .github/workflows/m0.yml` and `git diff --check a213ae4 01b1bf2` | No diagnostics. |

The [replay](../research/replay.py) matched 24 endpoints, 12 relationships and all ten roles. Across 100 edit comparisons, nine byte offsets and three source positions moved. Propagating through the full dependency graph missed zero of 1,536 cases. Direct dependencies alone missed 384. Five additional mutations to the plan column, source span, target span, offset adjustment and reverse traversal each produced the intended failure.

## Failure rehearsal and positive controls

For negative cases, a pass required the *intended* refusal. An unrelated error or a failed connection would fail the drill.

| Case | Observation |
|---|---|
| Skipped job | A skipped scope job blocked an otherwise successful run. |
| Correct target | The spelling check and independent replay accepted the signature at `[161,167)`. |
| Wrong target | The same spelling at the equation `[190,196)` passed the weak check. The replay rejected the link. |
| Weakened test | A product change that removed a protected test’s assertions was refused. |
| Duplicate claim | Replaying a grant preserved one entry. A competing grant was refused. |
| Valid handoff | A matching assignment, diff, checks, review and simulated approval passed locally. |
| Stale approval | Fresh checks on a changed head could not reuse its previous approval. A current simulated approval passed. |
| Withdrawn assignment | Revocation blocked a previously valid handoff. |
| Preserved patch | `git apply --check` confirmed the patch remained usable after withdrawal. |
| Repair limit | The initial failure and three unsuccessful revisions stopped the assignment. |
| Worker without a grant | A temporary Git receiver denied the task branch write. |
| Direct push | The receiver rejected `main` and every ref remained unchanged. |
| Mixed push | The receiver rejected both the allowed task ref and `main` in one request. No ref advanced. |
| Permitted branch | Only the exact authorized task ref advanced to the expected commit. |

## Independent review and reruns

The independent review of `1697902` requested changes on behavior and implementation quality. The following regression cases reproduced the issues before correction and passed on `2b2446c`.

| Finding | Checked correction |
|---|---|
| Inherited Git settings could redirect a trial into the caller’s repository. | [Isolation tests](../../tools/m0/test_scope.py) preserved the caller’s branch, refs and index in a two-repository trial. |
| A moved target, dirty controller or different branch could appear current. | [Handoff tests](../../tools/m0/test_handoff.py) rejected a changed or missing fetched target, an edited control file and another ref at the same commit. |
| Discovery alone could accept a missing or skipped test. | In two clean temporary clones, deactivating `test_scope` gave 40 passing tests. Skipping it gave 41 tests with one skip. Ordinary discovery exited 0 in both. The [verifier](../../tools/m0/verify.py) exited 1 in both. |
| A later failure could leave a pass active. Reassignment could also block a legitimate rerun. | [Journal tests](../../tools/m0/test_journal.py) preserved the confirmed failure, required fresh evidence after reassignment or a blocked rerun and kept costs and failures across restarts. |

The follow-up review of `b16c665` found that some records could appear valid after a change of base, owner or task plan. The subsequent checks on `4517cab` covered the following cases.

| Trial | Result |
|---|---|
| Advance the base from A to B while the candidate stays at C. | The diff shrank from three files to one. Resubmitting the old checks, review or approval individually failed. Fresh records for the new change passed. |
| Retry a blocked run or reassign a task. | Previous check rows failed against a different attempt. Previously recorded contributors could not verify or review the same task after reassignment. Changing case or adding `@` could not disguise self-approval. |
| Edit the task plan, or invoke the tool from a different checkout. | The controller refused both attempts to issue a grant. After a committed prerequisite change it could revoke the old grant and check a new grant under the revised plan. |
| Switch the controller to another clean commit during verification. | Individual tests passed, then the verifier rejected the changed base. A clean run on an unchanged base succeeded. |
| Change `docs/CODEOWNERS` alongside product code. | The verifier rejected the mixed change. The ownership check covers all three GitHub locations. |
| Remove or skip a required guardrail test in disposable clones. | Plain discovery reported success with 52 tests or 53 including one skip. The full verifier exited 1 in both runs. |

The independent agent review of `4517cab` passed both behavioral compliance and implementation quality for the manual pilot. The reviewer also found that acknowledging a duplicate pass could leave an operator unsure which result was current. In `01b1bf2`, redelivery printed the latest blocked status and commit while preserving the original journal entries.

**Final independent review of `01b1bf2`.** The reviewer passed behavioral compliance and implementation quality with no open findings for the manual pilot. In four trials, redelivering an old pass after a block or failure, on either the same or a new head, preserved the journal byte for byte and left handoff blocked. The reviewer independently confirmed all 54 guardrail tests, 12 research tests and 14 rehearsal outcomes. Human approval and live GitHub enforcement remain separate.

## Workflow and operator checks

- The [workflow](../../.github/workflows/m0.yml) job scripts ran locally against disposable refs with file-only Git transport. The initial policy change passed the separate bootstrap checks. An ordinary product diff passed the scope and baseline checks. A policy-only diff went to separate review. A mixed diff, stale PR head and missing job were blocked. The final job also rejected missing receipts, skipped, canceled, neutral, failed and stale results.
- All seven local command blocks in the runbook ran in a clean clone using synthetic PR and approval records. The successful path ran before revocation. No candidate code ran in the controller.
- The [disabled ruleset](main.ruleset.json) matched GitHub’s [published request schema](https://github.com/github/rest-api-description/blob/d8b85842374ccd9fcb57bcaddae461ed98274794/descriptions-next/api.github.com/api.github.com.json) for creating a repository ruleset. GitHub Actions reported app ID `15368`. The actual source and check name still need confirmation on a hosted PR.

## What remains open

Before publication, read-only GitHub checks on 20 December found `main` at the starting point above, unprotected, with no active branch rules or installed workflows. The only listed collaborator was `@denbezrukov`. Requests for Actions permissions and detailed branch protection returned HTTP 403. The pilot leaves the ruleset disabled.

1. The maintainer must accept the baseline, expected answers and policy before granting M1 task 01. Real approval decisions, costs and review waiting time were unmeasured.
2. Keep publication manual. Arrange an eligible human approver distinct from the PR author. If the sole owner authored the PR, keep it in draft pending an eligible independent human. Verify the live PR head, target, review, checks and integration revision before a human merges.
3. Follow the [rollout procedure](README.md#github-rollout) before enabling enforcement. The local receiver demonstrates the intended policy only. Hosted CI, reviewer eligibility, credential isolation, bypass rights and actual server-side denials remain unverified. Keep automatic publication and merging disabled.
