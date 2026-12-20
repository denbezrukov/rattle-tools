"""Exercise actual committed trees. No diff or path names come from a worker."""
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

import scope
from verify import ROOT, TOOLS


class History(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.repo = self.root / "trusted"
        self.repo.mkdir()
        self.git("init", "-q", "--template=", "-b", "main")
        # CLI trials need their own policy and plan in the same checkout.
        self.cli = self.repo / "tools/m0"
        shutil.copytree(TOOLS, self.cli, ignore=shutil.ignore_patterns("__pycache__", "test_*.py"))
        for path in ("docs/research/staffing.py",
                     "docs/superpowers/plans/2026-12-20-live-contract-navigation.md"):
            (self.repo / path).parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(ROOT / path, self.repo / path)
        self.base = self.commit({"AGENTS.md": "rules", "tools/m0/test.py": "test"})
        self.git("switch", "-qc", "candidate")

    def git(self, *args):
        return scope.git(self.repo, "-c", "user.name=Test", "-c", "user.email=test@example.org",
                         "-c", "commit.gpgSign=false", *args)

    def commit(self, files):
        for name, contents in files.items():
            path = self.repo / name
            path.parent.mkdir(parents=True, exist_ok=True)
            if contents is None:
                path.unlink()
            else:
                path.write_text(contents, encoding="utf-8")
        self.git("add", "-A")
        self.git("commit", "-qm", "test change")
        return self.git("rev-parse", "HEAD")

    def candidate(self, files):
        head = self.commit(files)
        self.git("switch", "-q", "main")
        return head


class ScopeTests(History):
    def test_inherited_git_state_cannot_redirect_a_trial(self):
        # Both the caller and the trial live in this temporary directory.
        caller = self.root / "caller"
        caller.mkdir()
        scope.git(caller, "init", "--template=", "-q", "-b", "unrelated")
        (caller / "sentinel").write_text("staged")
        scope.git(caller, "add", "sentinel")
        scope.git(caller, "-c", "user.name=Demo", "-c", "user.email=demo@example.invalid",
                  "commit", "-qm", "sentinel")
        index = caller / ".git/index"

        def snapshot():
            return (scope.git(caller, "symbolic-ref", "HEAD"),
                    scope.git(caller, "for-each-ref"), index.read_bytes())

        before = snapshot()
        (caller / "sentinel").write_text("unstaged")
        with patch.dict(os.environ, GIT_DIR=str(caller / ".git"), GIT_WORK_TREE=str(caller),
                        GIT_INDEX_FILE=str(index)):
            self.git("switch", "-qc", "probe")
            self.git("add", "-A")
        self.assertEqual(snapshot(), before)

    def test_scope(self):
        head = self.candidate({"src/x.rs": "new"})
        self.assertEqual(scope.inspect(self.repo, self.base, head), "product")
        self.assertEqual(scope.inspect(self.repo, self.base, head, {"src/x.rs"}), "product")
        with self.assertRaisesRegex(ValueError, "outside"):
            scope.inspect(self.repo, self.base, head, {"src/y.rs"})
        run = subprocess.run(
            [sys.executable, "-I", "-B", self.cli, "scope", self.base, head],
            cwd=self.repo, capture_output=True, text=True, env=scope.isolated(),
        )
        self.assertEqual(run.returncode, 0, run.stderr)
        self.assertEqual(run.stdout.strip(), "product")

    def test_scope_requires_a_clean_base(self):
        head = self.candidate({"src/x.rs": "new"})
        (self.repo / "AGENTS.md").write_text("unreviewed policy")
        with self.assertRaisesRegex(ValueError, "clean"):
            scope.inspect(self.repo, self.base, head)

    def test_policy_requires_separate_review(self):
        head = self.candidate({"tools/m0/test.py": "different"})
        self.assertEqual(scope.inspect(self.repo, self.base, head), "policy-review")
        with self.assertRaisesRegex(ValueError, "protected"):
            scope.inspect(self.repo, self.base, head, {"tools/m0/test.py"})

    def test_ownership_files_are_protected_at_all_github_locations(self):
        for path in ("CODEOWNERS", ".github/CODEOWNERS", "docs/CODEOWNERS"):
            with self.subTest(path=path):
                self.assertTrue(scope.protected(path))
        head = self.candidate({"docs/CODEOWNERS": "* @new", "src/x.rs": "new"})
        with self.assertRaisesRegex(ValueError, "protected"):
            scope.inspect(self.repo, self.base, head)

    def test_rename_across_boundary(self):
        head = self.candidate({"tools/m0/test.py": None, "outside": "test"})
        with self.assertRaisesRegex(ValueError, "protected"):
            scope.inspect(self.repo, self.base, head)

    def test_changed_fixture(self):
        head = self.candidate({"fixtures/m1/a/src/lib.rt": "changed",
                               "fixtures/m1/a/specs/Lib.antt": "changed"})
        with self.assertRaisesRegex(ValueError, "fixture"):
            scope.inspect(self.repo, self.base, head)

    def test_rejects_nonregular_files(self):
        (self.repo / "link").symlink_to("AGENTS.md")
        head = self.candidate({})
        with self.assertRaisesRegex(ValueError, "regular"):
            scope.inspect(self.repo, self.base, head)

    def test_control_bytes_cannot_alias_an_allowed_path(self):
        head = self.candidate({"src/line\rname.rs": "new"})
        with self.assertRaisesRegex(ValueError, "path"):
            scope.inspect(self.repo, self.base, head, {"src/line\nname.rs"})

    def test_commits_must_be_current_and_related(self):
        head = self.candidate({"src/x.rs": "new"})
        for value in ("HEAD", head[:8], "--help", self.base):
            with self.subTest(value=value), self.assertRaises(ValueError):
                scope.inspect(self.repo, self.base, value)
        moved = self.commit({"base": "later"})
        with self.assertRaisesRegex(ValueError, "base"):
            scope.inspect(self.repo, self.base, head)
        with self.assertRaisesRegex(ValueError, "ancestor"):
            scope.inspect(self.repo, moved, head)
