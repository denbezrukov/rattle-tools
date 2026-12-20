import json
from pathlib import Path
import subprocess
import sys
import time
from unittest.mock import patch

import journal
from scope import isolated
from test_scope import History


class Assignment(History):
    def setUp(self):
        super().setUp()
        self.heads = [self.commit({"src/x.rs": str(i)}) for i in range(5)]
        self.git("switch", "-q", "main")
        self.path = self.root / "events.jsonl"
        self.grant = {
            "kind": "claim", "id": "a1", "task": "01", "base": self.base, "merged": {},
            "ref": "refs/heads/candidate",
            "owner": "worker", "approval": "grant-4", "verifier": "operator",
            "checks": {"spans": "both valid"}, "paths": ["src/x.rs"],
            "expires": int(time.time()) + 600, "limit_cents": 100,
        }

    def send(self, **event):
        journal.record(self.path, event, self.repo)

    def attempt(self, n, status="fail", **extra):
        return {"kind": "attempt", "claim": "a1", "head": self.heads[n], "status": status,
                "spent_cents": n + 1, "evidence": f"report-{n}", **extra}


class JournalTests(Assignment):
    def test_dirty_checkout_stops_claims_but_allows_withdrawal(self):
        self.send(**self.grant)
        (self.repo / "AGENTS.md").write_text("unreviewed policy")
        with self.assertRaisesRegex(ValueError, "clean"):
            self.send(**self.grant)
        with self.assertRaisesRegex(ValueError, "clean"):
            self.send(**self.attempt(0, "pass"))
        self.send(kind="revoke", claim="a1", reason="withdrawn")
        with self.assertRaisesRegex(ValueError, "clean"):
            self.send(**{**self.grant, "id": "a2"})
        with self.assertRaisesRegex(ValueError, "active"):
            journal.current(self.path)

    def test_duplicate_claim(self):
        self.send(**self.grant)
        self.send(**self.grant)
        self.assertEqual(len(self.path.read_text().splitlines()), 1)
        with self.assertRaisesRegex(ValueError, "active"):
            self.send(**{**self.grant, "id": "a2"})
        self.assertEqual(journal.current(self.path)["grant"], self.grant)

    def test_cli_must_use_the_policy_from_its_own_checkout(self):
        # A controller invoked by absolute path can otherwise authorize work
        # in one repo against a different repo's dependencies and protections.
        result = subprocess.run(
            [sys.executable, "-I", "-B", Path(__file__).parent, "record", self.path],
            cwd=self.repo, env=isolated(), text=True, capture_output=True, input=json.dumps(self.grant),
        )
        self.assertEqual(result.returncode, 1)
        self.assertIn("checkout root", result.stderr)
        self.assertFalse(self.path.exists())

    def test_cli_reports_latest_result_on_redelivery(self):
        self.send(**self.grant)
        old = self.attempt(0, "pass")
        self.send(**old)
        blocked = self.attempt(1, "blocked")
        self.send(**blocked)
        result = subprocess.run(
            [sys.executable, "-I", "-B", self.cli, "record", self.path],
            cwd=self.repo, env=isolated(), text=True, capture_output=True, input=json.dumps(old),
        )
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn(f"Current result blocked at {self.heads[1]}", result.stdout)
        self.assertEqual(journal.current(self.path)["latest"], blocked)
        self.assertEqual(len(self.path.read_text().splitlines()), 3)

    def test_competing_processes(self):
        workers = [subprocess.Popen(
            [sys.executable, "-I", "-B", self.cli, "record", self.path],
            cwd=self.repo, env=isolated(), stdin=subprocess.PIPE, stdout=subprocess.PIPE,
            stderr=subprocess.PIPE, text=True,
        ) for _ in range(2)]
        for i, worker in enumerate(workers):
            worker.stdin.write(json.dumps({**self.grant, "id": f"worker-{i}"}))
            worker.stdin.close()
        results = [worker.wait(timeout=10) for worker in workers]
        for worker in workers:
            worker.stdout.close()
            worker.stderr.close()
        self.assertCountEqual(results, [0, 1])
        self.assertEqual(len(self.path.read_text().splitlines()), 1)

    def test_revocation(self):
        self.send(**self.grant)
        self.send(kind="revoke", claim="a1", reason="withdrawn")
        with self.assertRaisesRegex(ValueError, "active"):
            journal.current(self.path)
        self.send(**{**self.grant, "id": "a2", "owner": "replacement"})
        with self.assertRaisesRegex(ValueError, "claim"):
            self.send(**self.attempt(0, "pass"))
        self.assertIsNone(journal.current(self.path)["latest"])

    def test_dependency(self):
        task = {**self.grant, "task": "02"}
        with self.assertRaisesRegex(ValueError, "prerequisite"):
            self.send(**task)
        with self.assertRaisesRegex(ValueError, "ancestor"):
            self.send(**{**task, "merged": {"01": self.heads[0]}})
        self.send(**{**task, "merged": {"01": self.base}})
        self.assertEqual(journal.current(self.path)["grant"]["task"], "02")

    def test_historical_claim_does_not_depend_on_the_current_plan(self):
        task = {**self.grant, "task": "02", "merged": {"01": self.base}}
        self.send(**task)
        self.send(**self.attempt(0))
        # A later policy change removes an old prerequisite. The journal must
        # still support withdrawal, while a replacement follows the new plan.
        with patch("journal.read_plan", return_value={1: set(), 2: set()}):
            self.send(kind="revoke", claim="a1", reason="plan changed")
            with self.assertRaisesRegex(ValueError, "prerequisite"):
                self.send(**{**task, "id": "a2"})
            self.send(**{**task, "id": "a2", "merged": {}})
            self.assertEqual(journal.current(self.path)["spent_cents"], 1)

    def test_restart_budget(self):
        self.send(**self.grant)
        self.send(**self.attempt(0))
        self.send(**self.attempt(1, "blocked"))
        self.assertEqual(journal.current(self.path)["repairs"], 0)
        self.send(**self.attempt(1))
        self.send(**self.attempt(1))
        self.send(**self.attempt(2))
        self.send(kind="revoke", claim="a1", reason="restart")
        self.send(**{**self.grant, "id": "a2"})
        self.assertEqual(journal.current(self.path)["repairs"], 2)
        self.send(**self.attempt(3, claim="a2"))
        with self.assertRaisesRegex(ValueError, "three"):
            journal.current(self.path)
        with self.assertRaisesRegex(ValueError, "three"):
            self.send(**self.attempt(4, "pass", claim="a2"))
        self.send(kind="revoke", claim="a2", reason="stopped")
        with self.assertRaisesRegex(ValueError, "three"):
            self.send(**{**self.grant, "id": "a3"})

    def test_reassigned_pass_needs_a_fresh_observation(self):
        self.send(**self.grant)
        self.send(**self.attempt(0, "pass"))
        self.send(kind="revoke", claim="a1", reason="reassign")
        self.send(**{**self.grant, "id": "a2"})
        with self.assertRaises(ValueError):
            self.send(**self.attempt(0, "pass", claim="a2"))
        self.send(**self.attempt(0, "pass", claim="a2", evidence="new check", spent_cents=5))
        self.assertEqual(journal.current(self.path)["latest"]["evidence"], "new check")
        self.assertEqual(journal.current(self.path)["spent_cents"], 5)

    def test_blocked_rerun_cannot_restore_an_old_pass(self):
        self.send(**self.grant)
        self.send(**self.attempt(0, "pass"))
        self.send(**self.attempt(0, "blocked", evidence="unavailable"))
        self.send(kind="revoke", claim="a1", reason="reassign")
        self.send(**{**self.grant, "id": "a2"})
        with self.assertRaisesRegex(ValueError, "fresh evidence"):
            self.send(**self.attempt(0, "pass", claim="a2", spent_cents=2))
        self.assertIsNone(journal.current(self.path)["latest"])
        self.send(**self.attempt(0, "pass", claim="a2", evidence="new check", spent_cents=3))
        self.assertEqual(journal.current(self.path)["latest"]["evidence"], "new check")

    def test_failure_remains_blocking_for_the_next_worker(self):
        self.send(**self.grant)
        self.send(**self.attempt(0, "fail"))
        self.send(kind="revoke", claim="a1", reason="reassign")
        self.send(**{**self.grant, "id": "a2"})
        with self.assertRaises(ValueError):
            self.send(**self.attempt(0, "pass", claim="a2", evidence="new check"))

    def test_failure_cannot_be_overwritten(self):
        self.send(**self.grant)
        self.send(**self.attempt(0))
        with self.assertRaisesRegex(ValueError, "already"):
            self.send(**self.attempt(0, "pass"))
        self.assertEqual(journal.current(self.path)["latest"]["status"], "fail")

    def test_cli_reports_stop_after_storing_the_third_repair(self):
        self.send(**self.grant)
        for n in range(3):
            self.send(**self.attempt(n))
        result = subprocess.run(
            [sys.executable, "-I", "-B", self.cli, "record", self.path],
            cwd=self.repo, env=isolated(), text=True, capture_output=True, input=json.dumps(self.attempt(3)),
        )
        self.assertEqual(result.returncode, 1)
        self.assertIn("three unsuccessful repairs", result.stderr)
        self.assertEqual(json.loads(self.path.read_text().splitlines()[-1])["event"], self.attempt(3))

    def test_limits(self):
        for key, value in (("limit_cents", 0), ("expires", 1), ("approval", " "),
                           ("paths", []), ("checks", {}), ("checks", {"M0 gate": "success"}),
                           ("limit_cents", True),
                           ("paths", ["../outside"]), ("verifier", "worker")):
            with self.subTest(field=key), self.assertRaises(ValueError):
                self.send(**{**self.grant, key: value})
        self.send(**self.grant)
        with patch("time.time", return_value=self.grant["expires"]):
            with self.assertRaisesRegex(ValueError, "expired"):
                journal.current(self.path)
        self.send(**self.attempt(0, spent_cents=99))
        with self.assertRaisesRegex(ValueError, "spending"):
            self.send(**self.attempt(1))
        self.send(**self.attempt(1, spent_cents=100))
        with self.assertRaisesRegex(ValueError, "budget"):
            journal.current(self.path)

    def test_worker_cannot_become_own_verifier(self):
        with self.assertRaisesRegex(ValueError, "verify"):
            self.send(**{**self.grant, "verifier": "@Worker"})
        self.send(**self.grant)
        self.send(**self.attempt(0))
        self.send(kind="revoke", claim="a1", reason="reassign")
        with self.assertRaisesRegex(ValueError, "verify"):
            self.send(**{**self.grant, "id": "a2", "owner": "new", "verifier": "Worker"})
        # A previous assignment on a different task does not disqualify a verifier.
        self.send(**{**self.grant, "id": "a3", "owner": "new", "verifier": "Worker",
                     "task": "02", "merged": {"01": self.base}})

    def test_main_cannot_be_a_task_ref(self):
        with self.assertRaisesRegex(ValueError, "ref"):
            self.send(**{**self.grant, "ref": "refs/heads/main"})

    def test_private_complete_journal(self):
        with self.assertRaisesRegex(ValueError, "outside"):
            journal.record(self.repo / "journal", self.grant, self.repo)
        self.send(**self.grant)
        self.assertEqual(self.path.stat().st_mode & 0o077, 0)
        with self.path.open("a") as out:
            out.write('{"kind":"revoke"')
        with self.assertRaises(ValueError):
            journal.current(self.path)
        with self.assertRaises(ValueError):
            journal.decode('{"kind":"claim","kind":"attempt"}')
