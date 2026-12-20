"""Verify the checked-in maintainer contract without a network or GitHub token."""
import json
import subprocess
import sys
import textwrap
import unittest

from handoff import MAINTAINER
from scope import PIN
from verify import ROOT


class ContractTests(unittest.TestCase):
    def workflow(self):
        return (ROOT / ".github/workflows/m0.yml").read_text(encoding="utf-8")

    def test_workflow(self):
        workflow = self.workflow()
        for fragment in ("pull_request:", "branches: [main]", "permissions: {}", PIN,
                         "github.event.pull_request.base.sha", "github.event.pull_request.head.sha",
                         'git checkout --quiet --detach "$BASE"', 'tools/m0 scope "$BASE" "$CANDIDATE"',
                         'tools/m0 verify "$RATTLE_CHECKOUT"', "needs: [scope, baseline]",
                         "if: ${{ always() }}", "toJSON(needs)", "M0 bootstrap", "M0 gate"):
            self.assertIn(fragment, workflow)
        for forbidden in ("pull_request_target", "secrets.", "paths-ignore:", "uses:",
                          "write-all", "git push", 'checkout "$CANDIDATE"'):
            self.assertNotIn(forbidden, workflow)
        self.assertEqual(workflow.count("permissions:"), 1)
        self.assertNotIn("-m unittest discover -s tools/m0", workflow)

    def test_final_job(self):
        # Exercise the actual final job's Python, including absent jobs and missing steps.
        inline = self.workflow().split("  gate:\n", 1)[1].split("<<'PY'\n", 1)[1]
        source = textwrap.dedent(inline.split("\n          PY", 1)[0])
        base, head = "1" * 40, "2" * 40
        good = {"result": "success", "outputs": {"checked": f"{base}/{head}"}}
        jobs = {"baseline": good, "scope": good}
        for change in (None, {}, {"result": "success"}, {**good, "result": "skipped"},
                       {**good, "result": "neutral"}, {**good, "result": "cancelled"},
                       {**good, "result": "failure"}, {**good, "outputs": {"checked": "old"}}):
            with self.subTest(change=change):
                values = jobs if change is None else {"scope": good, **({"baseline": change} if change else {})}
                result = subprocess.run(
                    [sys.executable, "-I", "-B", "-c", source], capture_output=True, text=True,
                    env={"BASE": base, "CANDIDATE": head, "JOBS": json.dumps(values)},
                )
                self.assertEqual(result.returncode == 0, change is None, result.stderr)
                if change is not None:
                    self.assertIn("incomplete", result.stderr)

    def test_review_contract(self):
        self.assertIn(f"* @{MAINTAINER}", (ROOT / ".github/CODEOWNERS").read_text())
        for name in ("AGENTS.md", ".github/ISSUE_TEMPLATE/task.md", ".github/pull_request_template.md",
                     "docs/factory/README.md"):
            content = (ROOT / name).read_text().lower()
            for word in ("human", "approval", "evidence", "base", "head"):
                self.assertIn(word, content, name)

    def test_ruleset_is_inactive_and_strict(self):
        template = json.loads((ROOT / "docs/factory/main.ruleset.json").read_text())
        self.assertEqual(template["target"], "branch")
        self.assertEqual(template["enforcement"], "disabled")
        self.assertEqual(template["bypass_actors"], [])
        self.assertEqual(template["conditions"]["ref_name"], {"include": ["refs/heads/main"], "exclude": []})
        rules = {r["type"]: r.get("parameters") for r in template["rules"]}
        for name in ("deletion", "non_fast_forward"):
            self.assertIn(name, rules)
        review = rules["pull_request"]
        self.assertEqual(review["required_approving_review_count"], 1)
        for option in ("dismiss_stale_reviews_on_push", "require_last_push_approval",
                       "require_code_owner_review", "required_review_thread_resolution"):
            self.assertIs(review[option], True)
        status = rules["required_status_checks"]
        self.assertTrue(status["strict_required_status_checks_policy"])
        self.assertEqual(status["required_status_checks"], [{"context": "M0 gate", "integration_id": 15368}])
