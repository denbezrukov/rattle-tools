"""Small schedules that can be checked by hand."""
import unittest

from staffing import steps


class StaffingTest(unittest.TestCase):
    def test_dependency_waits_for_review(self):
        chain = {1: set(), 2: {1}, 3: {2}}
        self.assertEqual(steps(chain, workers=3, review=0), 3)
        self.assertEqual(steps(chain, workers=3, review=1), 6)

    def test_one_reviewer_can_overlap_development(self):
        independent = {1: set(), 2: set(), 3: set()}
        for workers in (1, 2, 3):
            self.assertEqual(steps(independent, workers, review=1), 4)

    def test_numeric_order_can_leave_an_implementer_idle(self):
        # Starting 2 first lets the worker do 1 while the human reviews 2.
        needs = {1: set(), 2: set(), 3: {2}}
        self.assertEqual(steps(needs, 1, 1, rule="number"), 5)
        self.assertEqual(steps(needs, 1, 1, rule="chain"), 4)
        self.assertEqual(steps(needs, 1, 1, rule="minimum"), 4)

    def test_longer_editor_work_can_overlap(self):
        needs = {15: set(), 16: {15}, 17: {15}}
        self.assertEqual(steps(needs, 1, 1, editor=3), 9)
        self.assertEqual(steps(needs, 2, 1, editor=3), 7)
