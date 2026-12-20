from contextlib import redirect_stderr, redirect_stdout
import io
import os
from pathlib import Path
import unittest
from unittest.mock import patch

import verify
from test_scope import History


class CheckoutTests(History):
    def test_baseline_cannot_change_mid_run(self):
        self.candidate({"AGENTS.md": "revised policy"})
        # Move the clean checkout between the replay and the child test suite.
        with patch.object(verify, "ROOT", self.repo), patch.object(verify, "subprocess") as child:
            child.run.side_effect = lambda *args, **kwargs: self.git("switch", "-q", "candidate")
            with redirect_stdout(io.StringIO()), self.assertRaisesRegex(ValueError, "trusted base"):
                verify.baseline(Path(os.environ["RATTLE_CHECKOUT"]))


class VerificationTests(unittest.TestCase):
    def test_pilot_needs_every_named_case(self):
        with redirect_stderr(io.StringIO()), self.assertRaisesRegex(ValueError, "cases"):
            verify.run_pilot(unittest.TestSuite())
        missing = unittest.FunctionTestCase(lambda: self.skipTest("skipped"))
        with redirect_stderr(io.StringIO()), self.assertRaisesRegex(ValueError, "cases"):
            verify.run_pilot(unittest.TestSuite([missing]))

    def test_missing_case(self):
        def sample():
            pass

        def unavailable():
            raise unittest.SkipTest("fixture missing")

        def failed():
            self.fail("wrong target")

        expected = {"sample"}
        with redirect_stderr(io.StringIO()):
            verify.run_cases(unittest.TestSuite([unittest.FunctionTestCase(sample)]), expected)
            for cases, names in [
                ([], expected), ([], set()), ([sample], {"another"}), ([sample, sample], expected),
                ([unavailable], {"unavailable"}), ([failed], {"failed"}),
            ]:
                with self.subTest(names=names), self.assertRaisesRegex(ValueError, "cases"):
                    verify.run_cases(unittest.TestSuite(map(unittest.FunctionTestCase, cases)), names)

    def test_required_jobs(self):
        good = {"scope": "success", "baseline": "success"}
        verify.require_success(good)
        for value in ("skipped", "cancelled", "neutral", "", "failure", None, True):
            with self.subTest(value=value), self.assertRaisesRegex(ValueError, "jobs"):
                verify.require_success({**good, "baseline": value})
        for incomplete in ({}, {"baseline": "success"}, {**good, "unexpected": "success"}):
            with self.subTest(incomplete=incomplete), self.assertRaisesRegex(ValueError, "jobs"):
                verify.require_success(incomplete)
