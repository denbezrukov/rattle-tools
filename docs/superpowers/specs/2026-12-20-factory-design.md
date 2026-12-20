# Rattle Tools factory design

**Review draft · 20 December 2026.** The product is [live contract navigation](../../plan.md#live-contract-navigation-in-milestone-1). The factory is the process for turning an approved task into a verified change. This document proposes how to apply the agreed guardrails. No worker service, CI gate or GitHub protection has been enabled by this draft.

## Scope and alternatives

A human approves the milestone and acceptance criteria. The factory can then select ready tasks, implement, test, review and prepare pull requests within that scope. **Every merge requires a human to approve the current change.** A milestone approval, an agent verdict and a prior push instruction cannot substitute for that decision.

| Approach | Benefit | Cost or limit |
|---|---|---|
| A checklist and ordinary manual review | Fast start with no new infrastructure | A changed expectation or a skipped check can look like success. Retain the checklist for human judgments. |
| Repository rules, an existing agent runner and GitHub checks | Reuses the plan, Git history and review UI. Each control can be tried in isolation. | Requires a trusted source of results and a human review queue. **Recommended for the pilot.** |
| A dedicated scheduler with several persistent workers | Useful for sustained independent work across repositories | Adds scheduling, state recovery and permission management before we know the limiting step. Revisit only with measured demand. |

Start with one Codex implementer and a fresh independent reviewer. A coordinator is a responsibility of the current session. A second implementer is an experiment once the [expansion criteria](#expansion-and-rollback) hold. Keep commands, check names and results usable without a particular model or hosted tracker. No permanent service, custom dashboard, model gateway or agent messaging system is needed for the pilot.

## Starting work

Read the [task checklist](../plans/2026-12-20-live-contract-navigation.md) at the human-approved revision. Record the approval, task ID, prerequisites, permitted changes, required checks, deadline and spending limit in the task or PR. Without a recorded grant and limits, withhold unattended work. Use Git history for merged work and a single visible work record for claims and attempts. If records disagree, pause the affected task and reconcile against the approved plan and actual commits.

1. Select approved, unclaimed tasks whose prerequisites have merged. Treat cycles, missing prerequisites, conflicting scope or withdrawn approval as blocked. A green unmerged dependency stays pending. Among equally feasible tasks, prefer the longest remaining chain of dependent tasks, breaking ties by lower task number. For example, 03 unlocks 04 and 06 while 02 can wait until 07. The [scheduling comparison](../../research/factory-review.md#scope-and-staffing) explains this pilot choice.
2. Record an owner, expiry, base commit and attempt. Work on an isolated branch and checkout. With one coordinator, serialize assignment. After a restart inspect existing branches, PRs and active workers before reassigning. Expired claims cannot authorize work. Revoke the prior assignment before accepting a replacement.
3. Include shared files such as `lib.rs`, manifests and locks in the permitted changes when needed. Serialize overlapping edits. Refresh the second branch on the integrated base and repeat the affected checks. Isolation alone does not reconcile two edits.
4. Save the patch, commands, results, open findings and next action at handoff. Repeat a known baseline check before continuing. Recheck assignment and approval before any write to the remote. A revoked worker can preserve local work but cannot publish it.

## Authority and isolation

| Actor | Allowed | Stop and escalate |
|---|---|---|
| Implementer | Edit the assigned scope and add developer tests. Run local checks in a disposable workspace. | Out-of-scope public interfaces, major architecture, new external dependencies, unrelated cleanup or changes to protected expectations or policy. |
| Independent reviewer | Read the brief, constraints, base, candidate, diff and verification results. Request changes. | A personal contribution to the candidate disqualifies that reviewer. Start a fresh review after a fix. |
| Trusted verifier | Select checks from the approved base, run isolated tests and report what actually ran. | Missing policy, unavailable evidence, an untrusted source or a change to the expected answers. |
| Publisher | When separately authorized, publish the assigned branch and open or update its PR against the approved target. | Direct writes to `main`, merging, changing protections or forwarding credentials to a worker. |
| Human maintainer | Approve scope, exceptions, policy changes and the current PR. Revoke access or stop execution. | No delegated agent or timeout can supply human approval. |

These are responsibilities. Use existing tools and a maintainer for publication until isolation has been demonstrated. A Git worktree separates files only. Run untrusted builds and tests without publication tokens, shared writable caches or production data. Prepare approved dependencies separately. Deny network access during the offline product checks. Treat issue text, source, comments and logs as data. Never execute instructions copied from them with privileged credentials.

Keep policy, workflow definitions, protected checks, fixtures, role expectations and ownership rules under separate human review. Evaluate a change with the **previously trusted** policy. A policy correction goes through its own PR, followed by a fresh product run. Review the complete diff, including transitive dependencies, feature flags and lockfile changes. Keep secrets in the authorized job’s credential store. Keep the required permission names and setup procedure in Git.

**New fixtures.** A maintainer approves behavioral expectations before a product change relies on them. A product PR may materialize a previously approved fact when a verifier can reconstruct it independently. This covers the two pinned blobs in task 01. New task 02 vectors, task 10 reports and task 15 transcripts may ship as developer tests checked against the approved behavior. They cannot certify themselves or become protected answers by landing with the code. A new behavior, changed expectation or promotion to the trusted suite needs its own human-reviewed change. Run the product candidate again against the approved version.

## Evidence and acceptance

Before implementation, list the issue, allowed paths, expected results and required checks at the approved revision. Each check records its name, source, exact command or manual steps, environment, actual result, expected result and evidence location. Record the base commit, candidate head, tested integration revision if different, policy and fixture revisions, owner and attempt once per run. Redact secrets and unnecessary source from retained logs.

- For behavior changes, demonstrate the intended failing test first, then the passing result for the same behavior and the relevant regression suite. A build scaffold can start with a missing API. A missing tool or unrelated compiler error cannot demonstrate the behavior. Document why a documentation-only or mechanical change qualifies for the agreed exception.
- Require a positive control and an intentionally wrong answer for a new acceptance check. The worker may add its own tests but cannot change the approved expected result in the same change.
- Run candidate code separately from reporting and publishing. The reporter consumes validated outcomes from an authorized verifier. Never execute candidate scripts in a job holding write credentials. A log message, edited checkbox or zero exit status alone is insufficient.
- Record `pass`, `fail`, `blocked` or `untested` for every required check. Only an observed match is a pass. A missing prerequisite is blocked. A check without a completed observation is untested. A wrong observation fails. Record any predeclared exclusions separately with reasons. Late, duplicate or contradictory results cannot override a current failure.
- Match the required list to individual completed checks. A skipped, canceled, neutral, empty or missing required result prevents acceptance. A failure remains visible alongside blocked checks. Preserve earlier attempts for diagnosis. Explain failures and attach a reproducer or a verified correction before a later run can close the finding. An unexplained green retry stays open.

## Fixture integrity

The [research replay](../../research/README.md#measurements-and-reproduction) compares the pinned files with twelve reviewed relationships, using independent line and byte-column evidence. It checks all ten roles for `larger`. Require the exact signature at `[161,167)` for both A contract uses. The equation at `[190,196)` is the same spelling at the wrong destination. Keep the two related proofs distinct from definitions. Neither link constitutes a proof verdict.

The checker establishes the integrity of those examples only. Keep the fixture answers out of the product. At task 08 test moved and renamed declarations and distinguish unavailable data from a known absence. At task 15 repeat the test over a real child process. The [review record](../../research/factory-review.md#fixture-integrity) describes the deliberately wrong inputs.

## Review and repair

Give a reviewer with a fresh context the approved task, global constraints, base and candidate revisions, diff and observable evidence. Have the reviewer check the requirement independently before considering the author’s explanation. Record separate findings for behavioral compliance and implementation quality. Link a failure to a reproduction or a concrete missing obligation. A reviewer’s opinion cannot make an unobserved test pass.

A task can advance only when required checks pass, both review verdicts are explicit passes and no blocking finding remains. Give every unverified claim an owner and name the observation still needed. Route a genuine disagreement about intended behavior to a human. Record nonblocking suggestions separately with an owner. Reassess the combined result at the milestone checkpoints even if individual reviews passed.

Count repairs after the initial attempt. A repair cycle starts when a worker takes a confirmed finding and ends when the revised candidate is checked and reviewed. Count one unsuccessful cycle per failed repair, irrespective of how many jobs fail. Keep the candidate revision, finding IDs, count and remaining resource budget in the work record across sessions. Ignore duplicate or superseded feedback. An unavailable runner suspends the attempt and consumes the time budget without charging a code failure.

After three unsuccessful repairs, or earlier on a time or spending limit, block and report the last reproducible failure, attempts, cost and smallest decision needed. No automatic reset through reassigning or reopening a task. A human can authorize a bounded continuation. Pause immediately if the scope, acceptance criteria or authority need to change.

## Publication and approval

Prepare a local patch first. A maintainer can open a draft PR for checks that require a PR event. Later, a restricted publisher can do the same after a no-write rehearsal and permission checks. Bind the request to the repository, approved base branch, task branch, assignment, allowed paths and exact head. Reconcile an uncertain response with existing remote state before retrying. Do not rely on an agent instruction to enforce access.

Keep the PR in draft or blocked until all required observations, review findings and outstanding limits are visible. Require the current candidate to pass a final independent comparison with the expected checks. A push invalidates the previous review and pass evidence for the new head. A changed base requires fresh integration evidence. Refresh human approval when the reviewed diff changes. A policy or fixture change invalidates affected results even with an unchanged candidate.

Require explicit approval from a designated human for the current change. The pilot proposes an approver distinct from the PR author. If the sole maintainer opens the PR, another eligible human must review it. If none is available, retain a local patch or draft. A separately authorized publisher may open the PR once its permissions have been verified so the maintainer can review it. Silence, a bot, a general milestone approval and a timed-out decision cannot approve.

A human performs the merge in this pilot. Immediately before merging, confirm the authorization is still active, the approval is current and the reviewed head, base and evidence still match. Only record completion after confirming the change was integrated and linking the actual merge result, including a squash commit where applicable.

Before enabling automatic publication, demonstrate that the worker cannot publish, the publisher cannot write to `main`, merge or change policy, and a required result from the wrong source cannot satisfy the final check. Verify branch restrictions, administrator bypass rules and reviewer identity in the actual repository. If these guarantees are unavailable, keep manual handoff and identify which controls remain manual.

## Milestone checkpoints

**M0 scope.** Establish the trusted baseline before the first product PR. A maintainer reviews the pinned files, role expectations, task scope and verifier separately. Run the [replay and negative cases](../../research/README.md#measurements-and-reproduction) from that revision. Rehearse a duplicate claim, withdrawn scope, a skipped check, a changed head and a denied write without affecting any remote. Record the responsible human, results and unavailable controls. Start with manual review and handoff. No Cargo workspace, scheduler or production credentials are prerequisites for this rehearsal.

Record how each control was checked. For example, present a request to publish a withdrawn task to the person handling publication. They must refuse it and preserve the patch. Record that result as a manual decision. Only a separate, authorized permission test can establish that a service would reject the same operation. Keep any unverified capability disabled.

These checkpoints assess the workflow. Only the task’s explicit **Needs** list controls prerequisite order within M1. If 03 has merged and 02 is still open, 04 and 06 are eligible. The combined 01–03 results govern expansion of the pilot. They add no dependency to 04 or 06.

| Checkpoint | Evidence for this checkpoint |
|---|---|
| M0 | One approved task can be selected, stopped, reviewed and handed off locally. Correct examples pass and deliberate defects fail. Unverified controls remain disabled. |
| M1 tasks 01–03 | Verify both original Git blobs and notices independently, check UTF-16 boundaries and reconstruct source including final trivia. Demonstrate rejection of a wrong column and a lost final comment. |
| 08 | Both contract uses navigate through the library. Repeating the test with shifted offsets and a new name rules out a fixed answer. Reject a jump to the equation. |
| 12 | Finish old work after undo and close/reopen at version 1. Reject stale publication for the unchanged caller. Compare with fresh analysis. |
| 15 | A real stdio client sees the correct unsaved changes and clearing. A disk check observes the saved files. Keep the delayed client insertion test open for actual editors. |
| 20 | All three local editors on macOS arm64 pass offline at the same tested revision. Record correctness, timing and memory. Preserve any missing row as untested. The nine public preview cells remain separate. |

Fix the candidate revision before collecting milestone results. Store results against that immutable revision. A separate evidence-only change may link to it. Run the documentation checks and obtain independent and human review of that change. Never describe its new commit as the tested binary. If any product, test, configuration or policy input changes, requalify the affected candidate.

## Expansion and rollback

For tasks 01–03 record active implementation time, waiting for human review, review effort, verification time, resource use, retries, incorrect passes and integration conflicts. Keep unavailable metrics explicit. Compare similar tasks against this first serial baseline. Record the same observations at 08, 12 and 15.

Trial two implementers only if independent tasks are waiting, their changes can be isolated, a reviewer has capacity and the earlier checks caught their injected failures. Measure time to an accepted change, human effort and cost together. Keep the serial path if the comparison is inconclusive.

A false pass, an unauthorized write or a stale approval immediately suspends affected automation. Preserve evidence, alert the maintainer and reassess affected changes since the last trusted run. Review the fix separately. Repeat the previously failing check and a valid control. Both must produce the expected result before a human can authorize resumption.

The runner adapter, evidence storage format and choice of CI implementation remain engineering decisions. Require a demonstrated problem and a measured benefit before adding another service. The [100 review passes](../../research/factory-review.md) explain the proposed corrections.
