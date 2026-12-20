"""Independent, read-only M0 checks. Only import tests from the trusted checkout."""
from collections import Counter
from pathlib import Path
import subprocess
import sys
import unittest

# The isolated child receives the trusted script path but no project search path.
if __name__ == "__main__":
    sys.path.insert(0, str(Path(__file__).resolve().parent))

from scope import PAIR, PIN, git, isolated, require, trusted_base

ROOT = Path(__file__).resolve().parents[2]
TOOLS = Path(__file__).resolve().parent
RESEARCH = ROOT / "docs" / "research"
# Changing these names is a separate policy review. Discovery alone accepts zero tests.
CASES = {
    "test_replay.ReplayTest.test_valid_pairs_in_any_order",
    "test_replay.ReplayTest.test_csv_fields_are_named",
    "test_replay.ReplayTest.test_wrong_links_with_valid_token_spans",
    "test_replay.ReplayTest.test_same_spelling_at_another_position_on_the_same_line",
    "test_replay.ReplayTest.test_call_cannot_point_to_itself",
    "test_replay.ReplayTest.test_wrong_plan_role_with_correct_position",
    "test_replay.ReplayTest.test_extra_columns_cannot_silently_change_the_format",
    "test_replay.ReplayTest.test_equation_is_not_the_primary_signature",
    "test_staffing.StaffingTest.test_dependency_waits_for_review",
    "test_staffing.StaffingTest.test_one_reviewer_can_overlap_development",
    "test_staffing.StaffingTest.test_numeric_order_can_leave_an_implementer_idle",
    "test_staffing.StaffingTest.test_longer_editor_work_can_overlap",
}


def run_cases(suite: unittest.TestSuite, expected: set[str]) -> None:
    passed = Counter()

    class Observed(unittest.TextTestResult):
        def addSuccess(self, test):
            passed[test.id()] += 1
            super().addSuccess(test)

    result = unittest.TextTestRunner(resultclass=Observed, verbosity=2).run(suite)
    require(expected and result.wasSuccessful() and not result.skipped
            and result.testsRun == len(expected) and passed == Counter(expected),
            "required cases did not each pass once")


def require_success(results: dict) -> None:
    require(results == {"scope": "success", "baseline": "success"},
            "expected explicit success from both scope and baseline jobs")


def run_pilot(suite: unittest.TestSuite) -> None:
    required = (TOOLS / "required-tests.txt").read_text(encoding="utf-8").splitlines()
    require(len(required) == len(set(required)), "duplicate pilot cases")
    run_cases(suite, set(required))


def baseline(upstream: Path) -> None:
    upstream = upstream.resolve(strict=True)
    base = trusted_base(ROOT)
    for path, blob in PAIR.items():
        relative = path.removeprefix("fixtures/m1/")
        source = f"rattle/tests/programs/separate/{relative}"
        entry = git(upstream, "ls-tree", PIN, "--", source)
        require(entry == f"100644 blob {blob}\t{source}", f"unexpected upstream blob for {path}")
        require(git(upstream, "cat-file", "-t", blob) == "blob", f"missing blob for {path}")
    print(f"Trusted base {base}, Rattle {PIN}, both blobs match", flush=True)
    env = {**isolated(), "RATTLE_CHECKOUT": str(upstream)}
    subprocess.run([sys.executable, "-I", "-B", RESEARCH / "replay.py", upstream],
                   env=env, check=True)
    subprocess.run([sys.executable, "-I", "-B", Path(__file__)], env=env, check=True)
    trusted_base(ROOT, base)


if __name__ == "__main__":
    run_cases(unittest.TestLoader().discover(str(RESEARCH)), CASES)
    run_pilot(unittest.TestLoader().discover(str(TOOLS)))
