"""Exercise actual committed trees. No diff or path names come from a worker."""
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

import scope


class History(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.repo = self.root / "trusted"
        self.repo.mkdir()
        self.git("init", "-q", "-b", "main")
        self.base = self.commit({"AGENTS.md": "rules", "tools/m0/test.py": "test"})
        self.git("switch", "-qc", "candidate")

    def git(self, *args):
        return subprocess.check_output(
            ["git", "-C", self.repo, "-c", "user.name=Test", "-c", "user.email=test@example.org",
             "-c", "core.hooksPath=/dev/null", "-c", "commit.gpgSign=false", *args],
            text=True,
        ).strip()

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
    def test_scope(self):
        head = self.candidate({"src/x.rs": "new"})
        self.assertEqual(scope.inspect(self.repo, self.base, head), "product")
        self.assertEqual(scope.inspect(self.repo, self.base, head, {"src/x.rs"}), "product")
        with self.assertRaisesRegex(ValueError, "outside"):
            scope.inspect(self.repo, self.base, head, {"src/y.rs"})
        run = subprocess.run(
            [sys.executable, "-I", "-B", Path(__file__).parent, "scope", self.base, head],
            cwd=self.repo, capture_output=True, text=True,
        )
        self.assertEqual(run.returncode, 0, run.stderr)
        self.assertEqual(run.stdout.strip(), "product")

    def test_policy_requires_separate_review(self):
        head = self.candidate({"tools/m0/test.py": "different"})
        self.assertEqual(scope.inspect(self.repo, self.base, head), "policy-review")
        with self.assertRaisesRegex(ValueError, "protected"):
            scope.inspect(self.repo, self.base, head, {"tools/m0/test.py"})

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
