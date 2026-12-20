"""Reproduce the M1 staffing comparison in factory-review.md with Python 3.10+.

This is a finite calculation over the plan. It never dispatches work.
"""
from collections import Counter
from functools import cache
from itertools import combinations
from pathlib import Path
import re

PLAN = Path(__file__).resolve().parents[1] / "superpowers/plans/2026-12-20-live-contract-navigation.md"


def read_plan():
    rows = re.findall(r"^### Task (\d\d) — .*\n\n\*\*Needs\*\* — ([^.]+)\.",
                      PLAN.read_text(encoding="utf-8"), re.M)
    if [int(number) for number, _ in rows] != list(range(1, 21)):
        raise ValueError("Expected the 20 M1 tasks in order")
    needs = {}
    for number, group in rows:
        deps = set() if group == "None" else set(map(int, group.split(", ")))
        if not deps <= needs.keys():
            raise ValueError(f"Unknown or forward prerequisite for {number}")
        needs[int(number)] = deps
    return needs


def steps(needs, workers, review, unit=1, editor=1, rule="minimum"):
    """Return elapsed ticks. One review takes zero or one tick.

    To model half-step approvals, use two ticks for implementation.
    Ordered trials fill all free slots and review in order of arrival.
    """
    if review not in (0, 1) or rule not in ("minimum", "number", "chain"):
        raise ValueError("Unknown staffing scenario")
    tasks = frozenset(needs)
    duration = {i: editor if i in (16, 17, 18) else unit for i in tasks}

    @cache
    def depth(i):
        return 1 + max((depth(j) for j in tasks if i in needs[j]), default=0)

    def priority(i):
        return (-depth(i), i) if rule == "chain" else (0, i)

    @cache
    def remaining(done, busy, waiting):
        if done == tasks:
            return 0
        available = tasks.difference(done, dict(busy), waiting)
        ready = sorted((i for i in available if needs[i] <= done), key=priority)
        slots = min(workers - len(busy), len(ready))
        if rule == "minimum":
            starts = (jobs for size in range(slots + 1) for jobs in combinations(ready, size))
            approvals = (None, *waiting)
        else:
            starts = [ready[:slots]]
            approvals = waiting[:1] or (None,)
        options = []
        for new in starts:
            active = busy + tuple((i, duration[i]) for i in new)
            running = tuple(sorted((i, t - 1) for i, t in active if t > 1))
            finished = tuple(sorted((i for i, t in active if t == 1), key=priority))
            for approved in approvals:
                if not active and approved is None:
                    continue
                # Completed work can enter review only on the next tick.
                queue = tuple(i for i in waiting if i != approved)
                integrated = done if approved is None else done | {approved}
                if review:
                    queue += finished
                else:
                    integrated = integrated.union(finished)
                options.append(remaining(integrated, running, queue))
        return 1 + min(options)

    return remaining(frozenset(), (), ())


if __name__ == "__main__":
    needs = read_plan()
    counts = Counter()
    for size in range(len(needs) + 1):
        for subset in combinations(needs, size):
            done = set(subset)
            if all(needs[i] <= done for i in done):
                ready = [i for i in needs if i not in done and needs[i] <= done]
                counts[len(ready)] += 1
                if size == 0 or len(ready) >= 4:
                    print("After", subset, "ready", ready)
    print(sum(counts.values()), "valid sets by number of ready tasks", dict(sorted(counts.items())))
    for review, unit, editor in [(0, 1, 1), (1, 1, 1), (1, 2, 2), (1, 1, 3)]:
        print(f"Review {review / unit:g}, editor tasks {editor / unit:g}, implementers 1–4")
        for rule in ("minimum", "number", "chain"):
            print(rule, [steps(needs, n, review, unit, editor, rule) / unit for n in range(1, 5)])
