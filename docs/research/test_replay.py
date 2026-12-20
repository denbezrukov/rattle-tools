"""Run regression tests with RATTLE_CHECKOUT pointing to a pinned Rattle clone."""

import csv
import io
from itertools import product
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest

HERE = Path(__file__).resolve().parent
FIELDS = (
    "relation", "source", "source_start", "source_end", "source_token",
    "target", "target_start", "target_end", "target_token",
)


def csv_text(rows):
    data = io.StringIO()
    csv.writer(data, lineterminator="\n").writerows(rows)
    return data.getvalue()


class ReplayTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        checkout = os.environ.get("RATTLE_CHECKOUT")
        if not checkout:
            raise RuntimeError("Set RATTLE_CHECKOUT to a local clone of anthropics/rattle")
        cls.root = Path(checkout).resolve()

    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.research = Path(tmp.name) / "research"
        self.research.mkdir()
        shutil.copy(HERE.parent / "plan.md", self.research.parent)
        shutil.copy(HERE / "replay.py", self.research)
        self.csv = self.research / "navigation.csv"
        self.source = (HERE / "navigation.csv").read_text(encoding="utf-8")
        # Use a fixed order for mutations, even if the fixture's fields move.
        records = csv.DictReader(io.StringIO(self.source))
        self.assertCountEqual(records.fieldnames, FIELDS)
        self.rows = [[row[key] for key in FIELDS] for row in records]
        self.original = csv_text([FIELDS, *self.rows])

    def replay(self, data):
        self.csv.write_text(data, encoding="utf-8")
        return subprocess.run(
            [sys.executable, "-B", self.research / "replay.py", self.root],
            text=True, capture_output=True, cwd=self.research.parent,
        )

    def test_valid_pairs_in_any_order(self):
        for data in (self.source, csv_text([FIELDS, *reversed(self.rows)])):
            result = self.replay(data)
            self.assertEqual(result.returncode, 0, result.stderr)

    def test_csv_fields_are_named(self):
        swapped = csv_text(reversed(row) for row in [FIELDS, *self.rows])
        result = self.replay(swapped)
        self.assertEqual(result.returncode, 0, result.stderr)

    def test_wrong_links_with_valid_token_spans(self):
        # Keep every selected spelling valid. Only the relationship changes.
        rows = self.rows
        targets = {tuple(row[5:]) for row in rows}
        definitions = [i for i, row in enumerate(rows) if row[0] == "definition"]
        proofs = [i for i, row in enumerate(rows) if row[0] == "related_proof"]
        self.assertEqual((len(targets), len(definitions), len(proofs)), (7, 10, 2))

        def reject(changes):
            changed = [changes.get(i, row) for i, row in enumerate(rows)]
            result = self.replay(csv_text([FIELDS, *changed]))
            self.assertNotEqual(result.returncode, 0)
            self.assertIn("Unexpected navigation", result.stderr)

        # Try all six other destinations for each of the twelve sources.
        for i, row in enumerate(rows):
            for target in sorted(targets - {tuple(row[5:])}):
                with self.subTest(line=i + 2, target=target):
                    reject({i: [*row[:5], *target]})

        # A swap preserves the total number of each relation.
        for a, b in product(definitions, proofs):
            with self.subTest(swap=(a + 2, b + 2)):
                reject({a: ["related_proof", *rows[a][1:]], b: ["definition", *rows[b][1:]]})

    def test_same_spelling_at_another_position_on_the_same_line(self):
        # The x inside max and the theorem names inside needs.*-needs.
        for old, new in [("689,690,x", "687,688,x"), ("556,559,max", "575,578,max"),
                         ("707,721,impl-Tally-new", "737,751,impl-Tally-new")]:
            with self.subTest(original=old):
                self.assertIn(old, self.original)
                result = self.replay(self.original.replace(old, new, 1))
                self.assertNotEqual(result.returncode, 0)
                self.assertIn("Unexpected navigation", result.stderr)

    def test_call_cannot_point_to_itself(self):
        result = self.replay(self.original.replace("630,633,max", "685,688,max", 1))
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("Unexpected navigation", result.stderr)

    def test_wrong_plan_role_with_correct_position(self):
        plan = self.research.parent / "plan.md"
        text = plan.read_text(encoding="utf-8")
        self.assertIn("| Primary declaration |", text)
        plan.write_text(text.replace("| Primary declaration |", "| Defining equation |"),
                        encoding="utf-8")
        result = self.replay(self.original)
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("role", result.stderr.lower())

    def test_extra_columns_cannot_silently_change_the_format(self):
        for broken in (self.original.replace("target_token", "target_token,unexpected"),
                       self.original.rstrip() + ",surplus"):
            with self.subTest(header=broken.splitlines()[0]):
                result = self.replay(broken)
                self.assertNotEqual(result.returncode, 0)
                self.assertIn("navigation CSV", result.stderr)

    def test_equation_is_not_the_primary_signature(self):
        rows = self.original.splitlines()
        targets = [i for i, row in enumerate(rows) if row.endswith(",161,167,larger")]
        self.assertEqual(len(targets), 5)
        for i in targets:
            with self.subTest(line=i + 1):
                changed = rows.copy()
                changed[i] = rows[i].replace(",161,167,larger", ",190,196,larger")
                result = self.replay("\n".join(changed))
                self.assertNotEqual(result.returncode, 0)
                self.assertIn("Unexpected navigation", result.stderr)


if __name__ == "__main__":
    unittest.main()
