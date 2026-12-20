# Milestone 0 Factory Pilot Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal** — Hand off one authorized change locally, show why bad changes stop, and give the maintainer a repeatable check before the first product PR.

**Architecture** — One coordinator holds a private work record and an approved checkout. A small command-line tool inspects committed Git objects, compares observations with the grant and never publishes. A read-only CI workflow repeats the baseline checks. Only a disposable local receiver exercises writes in the rehearsal.

**Tech stack** — Python 3.10+ standard library on Linux or macOS, Git with `--no-lazy-fetch`, GitHub Actions on Ubuntu. No Cargo project, database or worker service.

**Spec** — [Factory design](../specs/2026-12-20-factory-design.md), [100 counterexamples](../../research/factory-review.md) and [M1 task contract](2026-12-20-live-contract-navigation.md). This is a separate policy change. No M1 task closes here.

## Global constraints

- One implementer and an independent reviewer. Every merge needs explicit human approval of the current change. A human performs the merge.
- Keep the coordinator, verifier, trusted expectations and publication credentials outside the worker’s control. No candidate code or upstream scripts run in the verifier.
- Use the previously trusted revision to judge a change. Only a separately reviewed policy change can update that baseline. Evaluate additions to the trusted suite independently.
- Record the head, integrated base, policy, fixture revision, assignment, attempt, evidence and limits. Pin Rattle at `3237c1496bb7566637d2bacf51c67d8c984d4e56`. Require the exact signature at `[161,167)`.
- Stop after three unsuccessful repairs or earlier on expiry, withdrawal or exhausted spending. No unattended publication, no live write probes and no new branch restrictions in a rehearsal.
- A successful local check has no GitHub authority. Record human decisions and remote protections separately. Never infer them from test data.

## Review focus

| Failure mode | Required observation | Task |
|---|---|---|
| A rename hides deletion of a protected file | Inspect both names and reject a mixed change. | 1 |
| A checker exits successfully after running no cases | A missing, skipped or empty required suite fails verification. | 2 |
| A second process replays a claim or resets a failed repair count | Serialize the journal and preserve the original count. | 3 |
| The head stays unchanged when the base or approved policy moves | Recheck the whole binding immediately before handoff. | 4 |
| A permitted branch and a forbidden branch arrive in one push | Reject the whole request and verify both refs. | 5 |

---

Run all commands from the repository root. Set `RATTLE_CHECKOUT` to a local Rattle repository containing the pin. Use `python3 -I -B tools/m0` for the CLI. Keep controller inputs outside the candidate checkout. For each task run its named test before implementation, confirm the expected failure, rerun after implementation and check the whole local suite before committing.

### Task 1 — Protect the policy and pinned files

**Files** — Create `tools/m0/{__main__,scope,test_scope}.py`.

**Interfaces** — Consume a trusted checkout and two full Git commit IDs. Produce `scope.inspect(repo: Path, base: str, head: str, allowed: set[str] | None = None) -> str` and the CLI `scope BASE HEAD`. Return `product` or `policy-review`. Invalid input or a prohibited change exits nonzero with the reason.

- [x] Add `test_rename_across_boundary`, `test_changed_fixture` and `test_scope` against temporary Git histories. Assert `inspect(repo, base, clean) == "product"` and require rejection for a mixed diff, stale base, nonregular entry, unapproved path or wrong blob.
- [x] Run `python3 -I -B -m unittest discover -s tools/m0 -p test_scope.py -v`. Expect the missing scope implementation first.
- [x] Read the complete base-to-head diff with rename detection disabled. Require the checked-out trusted base to be an ancestor. Protect policy, CI, ownership, plans, reviewed fixtures and tests. Route policy-only work separately. For the first pair allow only the two approved regular blobs together.
- [x] Rerun the named tests. Require the allowed product and separate policy examples to pass and each refusal to name its cause.
- [x] Commit the scope check, CLI and tests together.

### Task 2 — Establish the independent baseline

**Files** — Create `tools/m0/{verify,test_verify}.py`. Extend `tools/m0/__main__.py`.

**Interfaces** — Consume the trusted checkout and a local Rattle repository. Produce `verify.baseline(upstream: Path) -> None` via `verify RATTLE_CHECKOUT` and `verify.require_success(results: dict) -> None` for the final CI check.

- [x] Add `test_missing_case` and `test_required_jobs`. A missing test, zero cases or one skipped job must fail even if the remaining observations succeed. A complete named set passes.
- [x] Run `python3 -I -B -m unittest discover -s tools/m0 -p test_verify.py -v`. Expect the missing verifier.
- [x] Use the reviewed replay and regression cases at the trusted revision. Check the two M1 blob identities independently. Compare the expected named cases with completed cases. Require explicit success from each expected CI job and reject missing, canceled, neutral, failed and extra results.
- [x] Rerun the tests and `python3 -I -B tools/m0 verify "$RATTLE_CHECKOUT"`. Expect twelve reviewed relationships, ten roles, 100 edit comparisons, 1,536 graph cases and all 12 named research tests.
- [x] Commit the baseline and strict result checks.

### Task 3 — Record one assignment and bound repairs

**Files** — Create `tools/m0/{journal,test_journal}.py`. Extend `tools/m0/__main__.py`.

**Interfaces** — Consume the trusted M1 prerequisite lists and controller events via `record JOURNAL` on standard input. Produce `journal.record(path: Path, event: dict, repo: Path) -> None` and `journal.current(path: Path) -> dict`. The latter returns the active grant and latest attempt or refuses continuation.

- [x] Add `test_duplicate_claim`, `test_revocation`, `test_dependency`, `test_restart_budget` and `test_limits`. After the initial failure and three distinct failed repairs, require escalation. A repeated event and an unavailable runner cannot spend another repair.
- [x] Run `python3 -I -B -m unittest discover -s tools/m0 -p test_journal.py -v`. Expect the missing journal.
- [x] Serialize append and replay under a file lock in a private, coordinator-owned JSON Lines file. Require approval, task, integrated prerequisites, owner, base, exact paths, expected checks, deadline, budget and claim ID. Keep failures and cumulative spending across revocation and reassignment. Fail closed on malformed history.
- [x] Rerun the tests, including competing claims and restart from disk. Expect a single active assignment and no new attempt after a stop.
- [x] Commit the journal and tests.

### Task 4 — Require current evidence and human review

**Files** — Create `tools/m0/{handoff,test_handoff}.py`. Extend `tools/m0/__main__.py`.

**Interfaces** — Consume tasks 1 and 3, a fetched Git ref and a coordinator’s evidence record. Produce `handoff.check(repo: Path, journal_path: Path, ref: str, evidence: dict) -> None` via `handoff JOURNAL REF` with evidence on standard input.

- [x] Add `test_stale_head`, `test_stale_base`, `test_evidence` and `test_approval`. Require a changed head to fail even after checks are refreshed if the human review refers to the previous head.
- [x] Run `python3 -I -B -m unittest discover -s tools/m0 -p test_handoff.py -v`. Expect the missing handoff check.
- [x] Resolve the actual ref. Match the latest passing attempt, allowed diff and exact required checks with positive execution counts and expected observations. Require approved sources, both independent review verdicts, no blockers and an explicit current approval by a designated human distinct from the author. Treat evidence as a manual attestation. Do not grant publication rights.
- [x] Rerun with missing, duplicate, skipped, zero-count, wrong-source and stale observations plus a valid control. Expect nonzero on each violation.
- [x] Commit the handoff guard and coverage.

### Task 5 — Rehearse the failure scenarios without a live write

**Files** — Create `tools/m0/{rehearse,test_rehearse}.py`. Extend `tools/m0/__main__.py`.

**Interfaces** — Consume tasks 1–4 and the pinned Git objects. Produce `rehearse.run(upstream: Path) -> None` via `rehearse RATTLE_CHECKOUT`. Emit a distinct observed outcome for each case. A missed defect or a rejected valid control fails the command.

- [x] Add `test_rehearsal` and `test_mixed_push`. Require proof of the specific refusal and unchanged receiver refs. A transport outage cannot substitute for denial.
- [x] Run `python3 -I -B -m unittest discover -s tools/m0 -p test_rehearse.py -v` with `RATTLE_CHECKOUT` set. Expect the missing rehearsal.
- [x] Create disposable Git repositories with local transport only. Exercise a wrong implementation that passes a spelling check, an attempted test weakening, skipped CI, stale human approval, three failed repairs, duplicate claims, withdrawal and a real refused push to a local `main`. Check a permitted update separately. Use synthetic identities, no network and no production credentials.
- [x] Rerun the tests and `python3 -I -B tools/m0 rehearse "$RATTLE_CHECKOUT"`. Require the correct controls, the intended refusals and a preserved patch on withdrawal.
- [x] Commit the executable rehearsal.

### Task 6 — Integrate CI and manual review

**Files** — Create `AGENTS.md`, `.github/CODEOWNERS`, `.github/ISSUE_TEMPLATE/task.md`, `.github/pull_request_template.md`, `.github/workflows/m0.yml`, `docs/factory/README.md`, `docs/factory/main.ruleset.json` and `tools/m0/test_contract.py`. Update `README.md` and `docs/plan.md`.

**Interfaces** — Consume the commands above. Produce a read-only PR check named `M0 gate`, task and review records, and a maintainer procedure. The final job evaluates required outcomes even if an earlier job was skipped.

- [x] Add `test_workflow` and `test_review_contract`. Require no publishing permissions, trusted base selection, pinned upstream input, an unconditional final job and templates that identify the exact candidate and human.
- [x] Run `python3 -I -B -m unittest discover -s tools/m0 -p test_contract.py -v`. Expect missing workflow and instructions.
- [x] Fetch approved objects before verification. Never run PR code in a privileged context. Check bootstrap, policy-only review and ordinary product paths separately. Document the single-maintainer limitation, manual identity and integration checks, rollback, resource accounting and M1 checkpoints.
- [x] Run the local suite, validate the workflow syntax and exercise the final job with success, missing and skipped results. Record which settings require GitHub administration and a distinct eligible reviewer before activation.
- [x] Commit the workflow, owner rules, instructions, templates and tests.

## Qualification

The [qualification record](../../factory/m0-results.md) identifies the tested revision `01b1bf2`, results and remaining controls. Requalify after any executable or policy correction.

- [x] `python3 -I -B -m unittest discover -s tools/m0 -v` passed all 54 guardrail tests without skips.
- [x] `python3 -I -B tools/m0 verify "$RATTLE_CHECKOUT"` confirmed the pinned baseline and both named suites.
- [x] `python3 -I -B tools/m0 rehearse "$RATTLE_CHECKOUT"` demonstrated all 14 positive and negative controls.
- [x] Check the full diff, documentation links and CI definition. Obtain independent behavior and implementation feedback. Reproduce the findings, correct them and requalify locally.
- [x] Obtain independent review of the corrected controls and test results for the manual pilot.
- [ ] A maintainer separately accepts the baseline, verifies reviewer eligibility and checks live permissions before enabling enforcement or automated publication.
