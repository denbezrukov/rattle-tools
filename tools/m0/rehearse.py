"""Controlled failure cases. Only a fresh temporary, file-only Git receiver accepts writes."""
from contextlib import contextmanager
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import time

import handoff
import journal
from scope import PAIR, PIN, git, inspect, require
from verify import RESEARCH, require_success

BRANCH = "refs/heads/task-01"


def isolated():
    return {"PATH": os.environ["PATH"], "LC_ALL": "C", "GIT_ALLOW_PROTOCOL": "file",
            "GIT_CONFIG_GLOBAL": os.devnull, "GIT_CONFIG_NOSYSTEM": "1",
            "GIT_TERMINAL_PROMPT": "0"}


@contextmanager
def refused(label, reason, detail=None):
    try:
        yield
    except ValueError as error:
        require(reason in str(error), f"{label} failed for the wrong reason: {error}")
        print(f"PASS {label} — {detail or error}")
    else:
        raise ValueError(f"{label} was accepted")


def commit(repo, message):
    git(repo, "add", "-A")
    git(repo, "-c", "user.name=Rehearsal", "-c", "user.email=demo@example.invalid",
        "commit", "-qm", message)
    return git(repo, "rev-parse", "HEAD")


def prepare(root):
    repo = root / "trial"
    repo.mkdir()
    git(repo, "init", "-q", "--template=", "-b", "main")
    (repo / "AGENTS.md").write_text("Local rehearsal only\n")
    (repo / "tools/m0").mkdir(parents=True)
    shutil.copy(Path(__file__).with_name("test_scope.py"), repo / "tools/m0")
    return repo, commit(repo, "Local baseline")


def require_denial(result):
    require(result.returncode != 0 and "M0 receiver refused" in result.stderr
            and "pre-receive hook declined" in result.stdout, "no verified receiver refusal")


def receive_trial():
    """A server-side allowlist in a disposable bare repo, never a GitHub permission test."""
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        repo, base = prepare(root)
        bare = root / "receiver.git"
        git(repo, "clone", "--bare", "--no-local", "--template=", "-q", repo.as_uri(), str(bare))
        git(repo, "switch", "-qc", "task-01")
        (repo / "trial").write_text("candidate")
        head = commit(repo, "Candidate")
        hook = bare / "hooks/pre-receive"
        hook.parent.mkdir(exist_ok=True)
        hook.write_text(
            '#!/bin/sh\nset -eu\n'
            'if ! cmp -s "$GIT_DIR/authorized-update" -; then\n'
            '  echo "M0 receiver refused unapproved update" >&2\n'
            '  exit 1\nfi\n'
        )
        hook.chmod(0o700)

        def refs():
            output = git(bare, "for-each-ref", "--format=%(refname) %(objectname)")
            return dict(row.split() for row in output.splitlines())

        def push(*targets):
            return subprocess.run(
                ["git", "-C", repo, "push", "--porcelain", bare.as_uri(),
                 *(f"{head}:{ref}" for ref in targets)],
                env=isolated(), text=True, capture_output=True, timeout=15,
            )

        before = refs()
        require(before == {"refs/heads/main": base}, "unexpected receiver baseline")
        require_denial(push(BRANCH))
        require(refs() == before, "worker wrote without permission")
        print("PASS untrusted worker — no write grant")

        # An authorized publisher can only submit the exact branch, old ID and candidate.
        (bare / "authorized-update").write_text(f"{'0' * 40} {head} {BRANCH}\n")
        for label, targets in (("direct push", ["refs/heads/main"]),
                               ("mixed push", [BRANCH, "refs/heads/main"])):
            require_denial(push(*targets))
            require(refs() == before, "denied write changed refs")
            print(f"PASS {label} — pre-receive refused, all refs unchanged")
        push(BRANCH).check_returncode()
        after = refs()
        require(after == {**before, BRANCH: head}, "positive control failed")
        print("PASS permitted branch — only the expected task ref advanced")
        return before, after


def exercise_navigation(root, upstream):
    """Run a deliberately weak locator and compare its output with the approved replay."""
    data = root / "research"
    data.mkdir()
    shutil.copy(RESEARCH / "replay.py", data)
    shutil.copy(RESEARCH.parent / "plan.md", root)
    csv = (RESEARCH / "navigation.csv").read_text(encoding="utf-8")
    spec = (root / "trial/fixtures/m1/a/specs/Lib.antt").read_bytes()
    for locator, expected in ((spec.index, 161), (spec.rindex, 190)):
        start = locator(b"larger")
        end = start + len(b"larger")
        require(start == expected and spec[start:end] == b"larger", "spelling control failed")
        changed = csv.replace(",161,167,larger", f",{start},{end},larger", 1)
        (data / "navigation.csv").write_text(changed, encoding="utf-8")
        result = subprocess.run(
            [sys.executable, "-I", "-B", data / "replay.py", upstream],
            env=isolated(), cwd=root, capture_output=True, text=True, timeout=30,
        )
        if start == 161:
            require(result.returncode == 0, "valid signature rejected")
            print("PASS correct target — both checks accepted the signature")
        else:
            require(result.returncode and "Unexpected navigation" in result.stderr,
                    "independent verifier did not catch the equation")
            print("PASS wrong target — spelling passed, approved replay rejected the equation")


def example_evidence(base, head):
    """Synthetic controller input for a repository that exists only during this drill."""
    return {
        "repository": handoff.REPOSITORY, "target": "main", "ref": BRANCH,
        "author": "sample-publisher", "claim": "trial", "base": base, "head": head,
        "integrated": head, "policy": base, "fixtures": base, "upstream": PIN,
        "environment": "local simulation", "attempt": "sample-run",
        "checks": [
            {"head": head, "name": name, "source": "operator", "status": "pass",
             "count": 1, "observed": value, "command": "simulation", "evidence": "sample-log"}
            for name, value in (("signature", "[161,167)"), ("M0 gate", "success"))
        ],
        "review": {"head": head, "reviewer": "sample-reviewer", "behavior": "pass",
                   "quality": "pass", "blockers": [], "evidence": "synthetic review"},
        "approval": {"head": head, "login": handoff.MAINTAINER, "type": "User",
                     "state": "APPROVED", "evidence": "simulated, no human approval"},
    }


def exercise_handoff(root, upstream):
    repo, base = prepare(root)
    git(repo, "switch", "-qc", "task-01")
    for path, blob in PAIR.items():
        dest = repo / path
        dest.parent.mkdir(parents=True, exist_ok=True)
        dest.write_bytes(subprocess.check_output(
            ["git", "--no-replace-objects", "--no-lazy-fetch", "-C", upstream, "cat-file", "blob", blob],
            env=isolated(),
        ))
    exercise_navigation(root, upstream)
    source = repo / "locator.txt"
    source.write_text("signature")
    head = commit(repo, "Correct lookup")
    source.write_text("updated")
    changed = commit(repo, "Change after review")
    (repo / "tools/m0/test_scope.py").write_text("# no assertions\n")
    weakened = commit(repo, "Weaken the checks")
    failures = []
    for i in range(4):
        source.write_text(f"wrong answer {i}")
        failures.append(commit(repo, "Failed attempt"))
    git(repo, "switch", "-q", "main")
    git(repo, "update-ref", BRANCH, head)
    with refused("protected test", "protected", "existing test weakened, mixed diff refused"):
        inspect(repo, base, weakened)
    log = root / "trial.jsonl"
    grant = {
        "kind": "claim", "id": "trial", "task": "01", "base": base, "merged": {},
        "owner": "worker", "approval": "simulated grant", "verifier": "operator",
        "paths": [*PAIR, "locator.txt"], "checks": {"signature": "[161,167)"},
        "expires": int(time.time()) + 600, "limit_cents": 10,
    }
    journal.record(log, grant, repo)
    journal.record(log, grant, repo)
    require(len(log.read_text().splitlines()) == 1, "redelivery created another claim")
    with refused("duplicate claim", "already active"):
        journal.record(log, {**grant, "id": "another"}, repo)

    def report(revision, status, claim="trial"):
        journal.record(log, {"kind": "attempt", "claim": claim, "head": revision,
                             "status": status, "spent_cents": 0, "evidence": "sample-run"}, repo)

    report(head, "pass")
    good = example_evidence(base, head)
    handoff.check(repo, log, BRANCH, good)
    print("PASS valid handoff — simulated records match the approved tree")
    git(repo, "update-ref", BRANCH, changed)
    report(changed, "pass")
    updated = example_evidence(base, changed)
    with refused("stale approval", "approval"):
        handoff.check(repo, log, BRANCH, {**updated, "approval": good["approval"]})
    handoff.check(repo, log, BRANCH, updated)
    patch = root / "handoff.patch"
    patch.write_text(git(repo, "diff", "--binary", base, changed, "--") + "\n")
    journal.record(log, {"kind": "revoke", "claim": "trial", "reason": "withdrawn"}, repo)
    with refused("withdrawn claim", "active"):
        handoff.check(repo, log, BRANCH, updated)
    git(repo, "apply", "--check", str(patch))
    print("PASS preserved work — patch applies locally after withdrawal")
    journal.record(log, {**grant, "id": "repairs"}, repo)
    for i, revision in enumerate(failures):
        try:
            inspect(repo, base, revision, set(grant["paths"]))
        except ValueError as error:
            require("protected" in str(error), "unexpected repair failure")
        else:
            raise ValueError("a repair still weakening the test was accepted")
        report(revision, "fail", "repairs")
        if i < 3:
            require(journal.current(log)["repairs"] == i, "incorrect repair count")
    with refused("three unsuccessful repairs", "three unsuccessful repairs",
                 "4 verified failures including the initial attempt, escalation required"):
        journal.current(log)


def run(upstream: Path) -> None:
    print("M0 local rehearsal — all approvals and identities are synthetic")
    require_success({"scope": "success", "baseline": "success"})
    with refused("skipped job", "explicit success"):
        require_success({"scope": "skipped", "baseline": "success"})
    with tempfile.TemporaryDirectory() as tmp:
        exercise_handoff(Path(tmp), upstream.resolve(strict=True))
    receive_trial()
    print("Rehearsal complete. No live permission or human approval was tested.")
