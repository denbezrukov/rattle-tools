from copy import deepcopy
import os
import subprocess
import time

import handoff
import journal
from scope import PAIR, PIN, isolated
from test_scope import History


class HandoffTests(History):
    def setUp(self):
        super().setUp()
        self.path = self.root / "private.jsonl"
        self.ref = "refs/heads/candidate"
        self.git("update-ref", "refs/remotes/origin/main", self.base)
        files = {"src/x.rs": "first"}
        for path, blob in PAIR.items():
            files[path] = subprocess.check_output(
                ["git", "--no-replace-objects", "--no-lazy-fetch", "-C", os.environ["RATTLE_CHECKOUT"],
                 "cat-file", "blob", blob], text=True, env=isolated(),
            )
        self.head = self.candidate(files)
        self.grant = {
            "kind": "claim", "id": "trial", "owner": "worker", "task": "01", "merged": {},
            "base": self.base, "ref": self.ref, "paths": list(files),
            "limit_cents": 10, "expires": int(time.time()) + 600,
            "approval": "approved task", "verifier": "operator", "checks": {"spans": "correct"},
        }
        journal.record(self.path, self.grant, self.repo)
        self.submit(self.head)

    def reassign(self, **changes):
        journal.record(self.path, {"kind": "revoke", "claim": self.grant["id"],
                                   "reason": "reassign"}, self.repo)
        self.grant = {**self.grant, "id": "second", **changes}
        journal.record(self.path, self.grant, self.repo)

    def submit(self, head, *, attempt="trial-run"):
        claim, base = self.grant["id"], self.grant["base"]
        journal.record(self.path, {
            "kind": "attempt", "claim": claim, "status": "pass", "head": head,
            "spent_cents": 1, "evidence": attempt,
        }, self.repo)
        change = {"claim": claim, "base": base, "head": head}
        self.evidence = {
            "repository": "denbezrukov/rattle-tools", "target": "main", "ref": self.ref,
            "author": "publisher", **change,
            "integrated": head, "policy": base, "fixtures": base, "upstream": PIN,
            "environment": "Python 3", "attempt": attempt,
            "checks": [
                {**change, "attempt": attempt, "name": name, "source": "operator", "status": "pass",
                 "count": 1, "observed": value, "command": "run check", "evidence": "log"}
                for name, value in (("spans", "correct"), ("M0 gate", "success"))
            ],
            "review": {**change, "reviewer": "independent", "behavior": "pass",
                       "quality": "pass", "blockers": [], "evidence": "review"},
            "approval": {**change, "login": "denbezrukov", "type": "User",
                         "state": "APPROVED", "evidence": "review link"},
        }

    def check(self, **overrides):
        handoff.check(self.repo, self.path, self.ref, {**self.evidence, **overrides})

    def test_stale_head(self):
        self.check()
        old = self.evidence["approval"]
        self.git("switch", "-q", "candidate")
        changed = self.candidate({"src/x.rs": "revised"})
        with self.assertRaisesRegex(ValueError, "head"):
            self.check()
        self.submit(changed)
        with self.assertRaisesRegex(ValueError, "approval"):
            self.check(approval=old)
        self.check()

    def test_stale_base(self):
        for key in ("base", "policy", "fixtures", "integrated", "upstream", "claim", "attempt",
                    "target", "repository", "ref"):
            with self.subTest(field=key), self.assertRaises(ValueError):
                self.check(**{key: "changed"})
        self.commit({"another": "integrated"})
        with self.assertRaisesRegex(ValueError, "base"):
            self.check()

    def test_advancing_the_base_invalidates_each_observation(self):
        self.git("switch", "-q", "candidate")
        later = self.candidate({"src/x.rs": "revised"})
        self.submit(later)
        self.check()
        old = self.evidence
        # A -> B -> C. Reviews of the original three-file diff cannot cover
        # just the remaining file when main advances from A to B.
        self.git("merge", "--ff-only", self.head)
        self.git("update-ref", "refs/remotes/origin/main", self.head)
        self.reassign(base=self.head)
        self.submit(later, attempt="new-run")
        self.check()
        for field in ("checks", "review", "approval"):
            with self.subTest(field=field), self.assertRaises(ValueError):
                self.check(**{field: old[field]})
            stale = deepcopy(self.evidence[field])
            row = stale[0] if field == "checks" else stale
            row["base"] = self.base
            with self.subTest(base_only=field), self.assertRaises(ValueError):
                self.check(**{field: stale})

    def test_rechecking_requires_current_observations(self):
        old = self.evidence["checks"]
        journal.record(self.path, {"kind": "attempt", "claim": "trial", "status": "blocked",
                                  "head": self.head, "spent_cents": 1, "evidence": "outage"}, self.repo)
        self.submit(self.head, attempt="new-run")
        with self.assertRaisesRegex(ValueError, "check"):
            self.check(checks=old)
        self.check()

    def test_another_claim_cannot_reuse_decisions(self):
        old = self.evidence
        self.reassign(owner="replacement")
        self.submit(self.head, attempt="new-run")
        for field in ("review", "approval"):
            with self.subTest(field=field), self.assertRaises(ValueError):
                self.check(**{field: old[field]})
        self.check()

    def test_evidence(self):
        cases = self.evidence["checks"]
        for invalid in [[], cases[:-1], cases[1:], [*cases, cases[0]], None]:
            with self.subTest(checks=invalid), self.assertRaises(ValueError):
                self.check(checks=invalid)
        for key, value in [("count", 0), ("count", True), ("status", "skipped"), ("status", "neutral"),
                           ("source", "worker"), ("head", self.base), ("observed", "wrong"),
                           ("claim", "different"), ("attempt", "old"), ("base", self.head),
                           ("evidence", ""), ("command", " "), ("name", "extra")]:
            altered = deepcopy(cases)
            altered[0][key] = value
            with self.subTest(field=key, value=value), self.assertRaises(ValueError):
                self.check(checks=altered)

    def test_approval(self):
        for key, value in [("type", "Bot"), ("login", "someone"), ("state", "DISMISSED"),
                           ("evidence", "")]:
            with self.subTest(field=key), self.assertRaisesRegex(ValueError, "approval"):
                self.check(approval={**self.evidence["approval"], key: value})
        with self.assertRaisesRegex(ValueError, "approval"):
            self.check(author="DenBezrukov")
        for key, value in [("behavior", "fail"), ("quality", "untested"), ("blockers", ["open"]),
                           ("head", self.base), ("reviewer", "Worker"), ("reviewer", "publisher")]:
            with self.subTest(field=key), self.assertRaisesRegex(ValueError, "review"):
                self.check(review={**self.evidence["review"], key: value})

    def test_mentions_cannot_disguise_a_contributor(self):
        with self.assertRaisesRegex(ValueError, "approval"):
            self.check(author="@DenBezrukov")
        for reviewer in ("@Worker", "@PUBLISHER"):
            with self.subTest(reviewer=reviewer), self.assertRaisesRegex(ValueError, "review"):
                self.check(review={**self.evidence["review"], "reviewer": reviewer})

    def test_previous_implementer_cannot_review_after_reassignment(self):
        self.reassign(owner="replacement")
        self.submit(self.head, attempt="new-run")
        with self.assertRaisesRegex(ValueError, "review"):
            self.check(review={**self.evidence["review"], "reviewer": "worker"})
        self.check()

    def test_revoke_after_review(self):
        self.check()
        journal.record(self.path, {"kind": "revoke", "claim": "trial", "reason": "stop"}, self.repo)
        with self.assertRaisesRegex(ValueError, "active"):
            self.check()

    def test_fetched_target_and_trusted_checkout_must_remain_current(self):
        self.git("update-ref", "refs/remotes/origin/main", self.head)
        with self.assertRaisesRegex(ValueError, "target"):
            self.check()
        self.git("update-ref", "-d", "refs/remotes/origin/main")
        with self.assertRaisesRegex(ValueError, "target"):
            self.check()

    def test_dirty_control_file_blocks_handoff(self):
        (self.repo / "AGENTS.md").write_text("unreviewed rules")
        with self.assertRaisesRegex(ValueError, "clean"):
            self.check()

    def test_same_commit_on_wrong_ref_is_not_authorized(self):
        other = "refs/heads/wrong-task"
        self.git("update-ref", other, self.head)
        with self.assertRaisesRegex(ValueError, "ref"):
            handoff.check(self.repo, self.path, other, {**self.evidence, "ref": other})

    def test_confirmed_failure_invalidates_a_previous_pass(self):
        self.check()
        failure = {"kind": "attempt", "claim": "trial", "status": "fail", "head": self.head,
                   "spent_cents": 2, "evidence": "reproducer"}
        journal.record(self.path, failure, self.repo)
        journal.record(self.path, failure, self.repo)
        self.assertEqual(journal.current(self.path)["repairs"], 0)
        with self.assertRaisesRegex(ValueError, "passing attempt"):
            self.check()

    def test_declared_paths_cannot_omit_the_actual_change(self):
        journal.record(self.path, {"kind": "revoke", "claim": "trial", "reason": "narrow"}, self.repo)
        journal.record(self.path, {**self.grant, "id": "second", "paths": list(PAIR)}, self.repo)
        self.git("switch", "-q", "candidate")
        later = self.candidate({"src/x.rs": "outside"})
        journal.record(self.path, {
            "kind": "attempt", "claim": "second", "status": "pass", "head": later,
            "spent_cents": 2, "evidence": "trial-run",
        }, self.repo)
        with self.assertRaisesRegex(ValueError, "outside approved"):
            self.check(claim="second", head=later, integrated=later)
