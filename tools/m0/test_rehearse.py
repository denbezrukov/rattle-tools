from contextlib import redirect_stdout
import io
import os
from pathlib import Path
import subprocess
import sys
import unittest

import rehearse
from scope import isolated


class RehearsalTests(unittest.TestCase):
    def test_rehearsal(self):
        result = subprocess.run(
            [sys.executable, "-I", "-B", Path(__file__).parent, "rehearse", os.environ["RATTLE_CHECKOUT"]],
            text=True, env=isolated(), capture_output=True, timeout=60,
        )
        self.assertEqual(result.returncode, 0, result.stderr)
        for label in ("wrong target", "protected test", "skipped job", "stale approval",
                      "three unsuccessful repairs", "duplicate claim", "withdrawn claim",
                      "direct push", "mixed push", "permitted branch", "valid handoff"):
            with self.subTest(case=label):
                self.assertEqual(result.stdout.count("PASS " + label + " —"), 1)
        self.assertIn("local", result.stdout)
        self.assertIn("4 verified failures", result.stdout)
        self.assertIn("existing test weakened", result.stdout)

    def test_mixed_push(self):
        with redirect_stdout(io.StringIO()):
            before, after = rehearse.receive_trial()
        self.assertEqual(before["refs/heads/main"], after["refs/heads/main"])
        self.assertEqual(set(before), {"refs/heads/main"})
        self.assertEqual(set(after), {"refs/heads/main", "refs/heads/task-01"})
        self.assertNotEqual(after["refs/heads/main"], after["refs/heads/task-01"])

    def test_wrong_failure_cannot_pass(self):
        for reason in ("", "repository not found", "authentication failed", "pre-receive hook declined"):
            with self.subTest(reason=reason), self.assertRaises(ValueError):
                rehearse.require_denial(subprocess.CompletedProcess([], 1, "", reason))
