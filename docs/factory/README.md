# M0 operator runbook

M0 rehearses the [factory design](../superpowers/specs/2026-12-20-factory-design.md) before the first product PR. Follow the [implementation plan](../superpowers/plans/2026-12-20-factory-pilot.md) and [repository instructions](../../AGENTS.md). One coordinator maintains the record, one implementer prepares a patch, a fresh reviewer assesses the work and a human performs any merge.

**Authority.** The CLI checks local facts and the consistency of a maintainer’s records. It has no publication command. JSON cannot authenticate a person, prove that a test ran or guarantee a GitHub setting. Never accept a worker’s copy of the grant, a candidate script, a PR description or an example approval as the trusted record. Keep publication manual.

## Repeat the rehearsal

Use Python 3.10+ and Git supporting `--no-lazy-fetch` on Linux or macOS. Run from a clean, previously reviewed checkout. Set `RATTLE_CHECKOUT` to a local Git repository containing the pinned objects. A bare repository works. To prepare it once in an empty location, use the following commands with network access.

```sh
export RATTLE_CHECKOUT="$HOME/rattle-m0-upstream.git"
git init --bare "$RATTLE_CHECKOUT"
git -C "$RATTLE_CHECKOUT" fetch --no-tags --no-recurse-submodules --depth 1 \
  https://github.com/anthropics/rattle.git 3237c1496bb7566637d2bacf51c67d8c984d4e56
```

Run the checks offline. No Rattle compiler, Cargo, hosted agent, credentials or Python packages are needed.

```sh
python3 -I -B tools/m0 verify "$RATTLE_CHECKOUT"
python3 -I -B tools/m0 rehearse "$RATTLE_CHECKOUT"
```

`verify` requires a clean checkout at the same commit at the beginning and end of the run. It reads both reviewed Git blobs, runs the source replay and requires every named research case and [guardrail test](../../tools/m0/required-tests.txt) to pass once. Register new guardrail cases in that file through policy review. During development, `python3 -I -B -m unittest discover -s tools/m0 -v` runs the focused suite on a dirty checkout. It cannot provide an acceptance result.

`rehearse` drives the journal, Git inspection and handoff with synthetic identities, temporary inputs and a local bare receiver. Its receiver allows one exact ref update. A connection error is a failed drill. All temporary pushes use local file transport. The receiver hook belongs only to the drill.

## Assign work

1. A human accepts the baseline, policy, fixture identities, [task](../superpowers/plans/2026-12-20-live-contract-navigation.md) and limits. Complete the [task record](../../.github/ISSUE_TEMPLATE/task.md). The first eligible task is 01. Among feasible tasks prefer the longest remaining dependency chain. Serialize shared files, including `lib.rs`, manifests and locks.
2. Keep the approved base checked out at `HEAD` in a clean, operator-only clone. Run `scope`, `record` and `handoff` from its root using that clone’s copy of `tools/m0`. Give the worker a separate disposable checkout without write credentials, writable shared caches or access to the controller’s files. A separate account or sandbox must provide isolation. Worktrees alone share Git state.
3. Keep **one durable journal for this pilot**, outside every worker checkout. Grant the coordinator exclusive access to its directory. After restart reconcile that same file with active work, PRs and merged commits. Never reset a budget by starting an empty log. Human approval records belong to the maintainer. Store no tokens or confidential output.

The example below illustrates task 01. Replace sample limits, references and identities with the actual grant. Save the exact approved paths including the actual license and notice names determined during review. A grant describes one task. `merged` maps each direct prerequisite ID to its actual integrated commit, including a squash result. Confirm the association and current target manually. The tool checks the prerequisite IDs against the plan and verifies ancestry.

```sh
umask 077
install -d -m 700 "$HOME/.local/state/rattle-tools"
JOURNAL="$HOME/.local/state/rattle-tools/m0.jsonl"
BASE=$(git rev-parse HEAD)
REF="refs/m0/m1-01-a"
# Set EXPIRES to the approved UTC Unix timestamp in seconds.
python3 -I -B tools/m0 record "$JOURNAL" <<JSON
{
  "kind": "claim", "id": "m1-01-a", "task": "01", "base": "$BASE", "ref": "$REF",
  "owner": "worker-1", "verifier": "operator-1", "approval": "grant-1",
  "expires": $EXPIRES, "limit_cents": 500, "merged": {},
  "paths": [
    "Cargo.toml", "Cargo.lock", "rust-toolchain.toml", ".gitattributes",
    "fixtures/m1/a/src/lib.rt", "fixtures/m1/a/specs/Lib.antt",
    "fixtures/m1/README.md", "fixtures/m1/LICENSE", "fixtures/m1/NOTICE",
    "crates/core/Cargo.toml", "crates/core/src/lib.rs", "crates/core/src/text.rs",
    "crates/core/tests/source.rs"
  ],
  "checks": {"source": "pinned_inputs and checked_spans passed"}
}
JSON
```

Use one stable account ID per person or worker. Case differences and a leading `@` do not make someone a different contributor. A worker who recorded an attempt remains a contributor to that task after reassignment. Contributors cannot verify, review or approve their own work. The maintainer must also check for contributions outside the journal.

Duplicate delivery of an active grant is harmless. A second assignment is refused. Revoke a stopped worker before reassigning. The next grant needs a new ID. Keep limits cumulative for that task. A disconnected runner consumes time and suspends the attempt. If costs cannot be established, stop unattended execution.

Claims, passing attempts and handoffs require the clean approved base and its current task dependencies. You can still withdraw a grant after a plan change. The journal preserves earlier attempts and spending without applying new prerequisites to old grants.

## Check the candidate

The maintainer can open a draft PR to collect checks. Use the [PR template](../../.github/pull_request_template.md). For a real PR, fetch its latest head into an isolated local ref in the operator clone. Refresh the target as well. If the base moved, stop, integrate the change, review the new diff and obtain a fresh grant and evidence as needed.

```sh
# Set PR to the numeric pull request ID. Keep the assigned REF, BASE and JOURNAL.
git fetch --no-tags origin "refs/heads/main:refs/remotes/origin/main" \
  "+refs/pull/$PR/head:$REF" || exit 1
test "$(git rev-parse refs/remotes/origin/main)" = "$BASE" || exit 1
CANDIDATE=$(git rev-parse --verify "$REF") || exit 1
python3 -I -B tools/m0 scope "$BASE" "$CANDIDATE" || exit 1
```

`scope` checks a complete Git diff. `policy-review` requires separate maintainer review. Never route it through a product grant. `product` only identifies an eligible type of diff. Check the full diff and resolved dependencies manually. An approved verifier must run product-specific tests separately in a disposable, unprivileged environment, never by importing candidate code into the controller. Check both the correct result and an intentional defect. Machine checks for a task are independent of developer tests.

Record one outcome per evaluated candidate with the actual cumulative cost in cents and a durable evidence reference. Use `blocked` for a missing runner, `fail` for confirmed defects and `pass` only with the required passing observations. A failed head cannot be overwritten by a green retry. Attach the reproducer, finding IDs, test-first evidence, commands and correction to the referenced record. Escalate a disputed result to a maintainer.

A confirmed failure supersedes an earlier pass on the current head. Record it immediately. A new assignment may repeat a previously successful evaluation only with fresh evidence. If a failure concerns an earlier superseded candidate, stop and investigate the current candidate before resuming.

```sh
python3 -I -B tools/m0 record "$JOURNAL" <<JSON
{"kind":"attempt","claim":"m1-01-a","head":"$CANDIDATE","status":"pass",
 "spent_cents":120,"evidence":"run-1"}
JSON
```

After recording an attempt, check the current result and commit printed by the CLI. A duplicate delivery leaves the latest result in place. The command can acknowledge an earlier pass while the current candidate remains blocked.

An exhausted limit produces a nonzero exit even when the last result was saved. Preserve the patch, outstanding findings and remaining budget. Report the last reproducible failure and smallest decision needed. No fourth repair is automatic. To stop or release an assignment after handoff, record a withdrawal with the original ID and reason.

```sh
printf '%s\n' '{"kind":"revoke","claim":"m1-01-a","reason":"withdrawn by maintainer"}' |
  python3 -I -B tools/m0 record "$JOURNAL"
```

## Check the handoff

For an **active** assignment only, collect independent evidence and explicit human approval for the exact change. Skip the withdrawal example above on the successful path. The verifier checks the expected job source and run, including that named cases actually ran. The reviewer must have made no contribution to the change. Every example reference below represents a record the operator must actually inspect.

Record the claim, base and head on each check, review and approval. Include the attempt reference on each check. A new base can change the diff even if the head stays the same. In that case, obtain new checks and decisions. Never relabel old records to fit a new grant.

```sh
python3 -I -B tools/m0 handoff "$JOURNAL" "$REF" <<JSON
{
  "repository":"denbezrukov/rattle-tools","target":"main","ref":"$REF",
  "author":"separate-pr-author","claim":"m1-01-a","attempt":"run-1",
  "head":"$CANDIDATE","integrated":"$CANDIDATE","base":"$BASE",
  "policy":"$BASE","fixtures":"$BASE","upstream":"3237c1496bb7566637d2bacf51c67d8c984d4e56",
  "environment":"reviewed host, OS and toolchain record",
  "checks":[
    {"name":"source","source":"operator-1","status":"pass",
     "claim":"m1-01-a","base":"$BASE","head":"$CANDIDATE","attempt":"run-1",
     "command":"cargo test -p rattle-tools-core --test source","count":2,
     "observed":"pinned_inputs and checked_spans passed","evidence":"source-log-1"},
    {"name":"M0 gate","source":"operator-1","status":"pass",
     "claim":"m1-01-a","base":"$BASE","head":"$CANDIDATE","attempt":"run-1",
     "command":"inspect the two successful jobs and the M0 gate","count":1,
     "observed":"success","evidence":"actions-run-1"}
  ],
  "review":{"claim":"m1-01-a","base":"$BASE","head":"$CANDIDATE",
            "reviewer":"reviewer-1","behavior":"pass",
            "quality":"pass","blockers":[],"evidence":"independent-review-1"},
  "approval":{"claim":"m1-01-a","base":"$BASE","head":"$CANDIDATE",
              "login":"denbezrukov","type":"User",
              "state":"APPROVED","evidence":"human-review-1"}
}
JSON
```

This pilot requires a candidate that includes the base so the tested integration is the candidate itself. The base pins the policy and fixture expectations. A stale result, missing or skipped check, unverified status, wrong source, change outside scope, revoked claim or missing approval blocks handoff. A local success means only that the supplied records agree.

Repeat the fetch before the final handoff. The local check compares `origin/main`, the clean checkout and the assigned ref at entry and exit. It cannot detect an unfetched remote update. Stop on any fetch failure. Before merging, the human must directly confirm the current target, live PR branch and head, latest undisputed human approval, task authorization, required job identities, results and branch protections. Recheck after any change. Silence, timeouts and agent verdicts never authorize a merge. Record the actual integrated commit before releasing dependent work.


## GitHub rollout

The [workflow](../../.github/workflows/m0.yml) uses no token permissions, external actions, shared caches or publishing credentials. It fetches public objects, checks out the trusted base and reads candidate objects as data. The final job requires success and a matching base/head receipt from both upstream jobs. This is a baseline and scope check. Required product tests and live approvals remain separate.

1. **Bootstrap.** At base `a213ae4573390d9650ac23770354e5a6c2b28471` there is no previous M0 tool. The workflow restricts the change to initial policy paths and runs the previously reviewed research replay and tests. Its result has a different name, `M0 bootstrap (manual review)`. An independent reviewer and maintainer must assess the new verifier, workflow and controls separately. Never treat that first run as `M0 gate`.
2. **Policy updates.** The previous base remains authoritative. Review the proposed policy separately in an isolated checkout. Execute the full rehearsal on the proposed revision only after inspecting it. A workflow introduced or altered in a PR can change its own behavior. Check the actual workflow and source of each result. A job name alone is insufficient. After integration, rerun product checks against the newly accepted base.
3. **Eligibility.** The [owner file](../../.github/CODEOWNERS) and local check designate `@denbezrukov` for this pilot. The author and approver must differ. If the owner is the only eligible human and authored the PR, leave it in draft. Arrange a distinct authorized author or approve an additional eligible maintainer in a separate ownership and policy review. Never use an agent to stand in for the required human.
4. **Activation requires a maintainer.** Confirm a normal PR produced `M0 gate` through GitHub Actions on the intended integration. Check that approvals and reviews are usable. The [ruleset template](main.ruleset.json) is disabled and has no bypass actors. Review it in GitHub before activation. It targets only `refs/heads/main`, requires an up-to-date branch, one code-owner approval, approval after the last push, dismissal of stale reviews, resolved threads and the Actions check. Check the context and app ID against an actual run. Keep automatic merging off. Do not activate a rule that would leave the repository without a valid approval path.
5. **Observe before trusting.** Inspect effective rules, bypass privileges, token scopes, current review identity and required checks on the real repository. Keep publication manual until separately authorized permission tests demonstrate the worker cannot publish and the publisher cannot write to `main`, merge or change policy. Never probe production with an attempted write during M0.

Read-only checks for a maintainer with the necessary GitHub access include the following.

```sh
gh api repos/denbezrukov/rattle-tools/branches/main --jq '{protected, protection}'
gh api repos/denbezrukov/rattle-tools/rules/branches/main
gh api repos/denbezrukov/rattle-tools/actions/permissions
gh api "repos/denbezrukov/rattle-tools/pulls/$PR"
gh api --paginate "repos/denbezrukov/rattle-tools/pulls/$PR/reviews"
gh api --paginate "repos/denbezrukov/rattle-tools/commits/$CANDIDATE/check-runs"
```

An unavailable or unauthorized response leaves the control unverified. Confirm the latest PR review states and mergeability in GitHub, including changes requested or dismissed reviews. Check any tested merge revision separately if GitHub reports a different integration.

## Stop, recover and measure

On a false pass, stale approval or unauthorized write, suspend the affected route. Preserve the journal and evidence, notify the maintainer, recheck affected changes since the last trusted result and review a correction separately. Repeat the failed case and its valid control. Only a human can authorize resumption.

Capture implementation time, CI time, human review effort and waiting separately, actual spending, retries, conflicts and false passes for 01–03. Mark unknown costs explicitly. Reassess at 08, 12 and 15. Use two workers only when independent tasks wait and review has capacity. At 20 qualify all three editors on the same product revision. Follow the [checkpoint table](../superpowers/specs/2026-12-20-factory-design.md#milestone-checkpoints).
