"""A single coordinator's event log. The worker must not be able to write it."""
from contextlib import contextmanager
import fcntl
import json
import os
from pathlib import Path
import re
import stat
import sys
import time

from scope import ancestor, git, oid, protected, require, trusted_base
from verify import RESEARCH

# Reuse the approved task graph, never a copy supplied with the change.
sys.path.insert(0, str(RESEARCH))
from staffing import read_plan


def decode(raw: str) -> dict:
    def unique(pairs):
        obj = dict(pairs)
        require(len(obj) == len(pairs), "duplicate JSON key")
        return obj

    value = json.loads(raw, object_pairs_hook=unique)
    require(isinstance(value, dict), "expected a JSON object")
    return value


def text(value):
    return isinstance(value, str) and value.isprintable() and value.strip() == value and bool(value)


def identity(value):
    """Compare account IDs consistently, including a GitHub-style mention."""
    require(text(value) and re.fullmatch(r"@?[A-Za-z0-9][A-Za-z0-9_.-]*(?:\[bot\])?", value),
            "expected one account ID")
    return value.removeprefix("@").casefold()


def validate_grant(grant):
    fields = {"kind", "id", "task", "owner", "base", "ref", "merged", "paths", "approval",
              "verifier", "checks", "expires", "limit_cents"}
    require(set(grant) == fields, "missing or unknown grant fields")
    require(all(text(grant[k]) for k in ("id", "owner", "approval", "verifier")), "invalid grant")
    require(identity(grant["owner"]) != identity(grant["verifier"]), "worker cannot verify")
    oid(grant["base"])
    require(text(grant["ref"]) and grant["ref"].startswith(("refs/m0/", "refs/heads/"))
            and grant["ref"] != "refs/heads/main", "use a dedicated candidate ref")
    task, merged = grant["task"], grant["merged"]
    require(text(task) and re.fullmatch(r"[0-9]{2}", task) and task != "00", "invalid task ID")
    require(isinstance(merged, dict) and all(
        re.fullmatch(r"[0-9]{2}", key) and "00" < key < task for key in merged
    ), "invalid prerequisite IDs")
    for sha in merged.values():
        oid(sha)
    for key in ("expires", "limit_cents"):
        require(type(grant[key]) is int and grant[key] > 0, f"invalid {key}")
    paths, checks = grant["paths"], grant["checks"]
    require(isinstance(paths, list) and paths and all(
        text(p) and not {"", ".", ".."}.intersection(p.split("/"))
        for p in paths), "expected exact, relative product paths")
    require(isinstance(checks, dict) and checks and "M0 gate" not in checks
            and all(text(k) and text(v) for k, v in checks.items()),
            "expected task checks in addition to the reserved M0 gate")


def check_policy(repo, grant, contributors):
    """Apply today's plan only to work that can advance, never to past events."""
    trusted_base(repo, grant["base"])
    require(identity(grant["verifier"]) not in contributors, "past worker cannot verify this task")
    deps = {f"{i:02}": {f"{j:02}" for j in dep} for i, dep in read_plan().items()}
    require(grant["task"] in deps, "unknown task")
    require(grant["merged"].keys() == deps[grant["task"]], "missing or extra prerequisite")
    require(not any(protected(path) for path in grant["paths"]), "protected paths need policy review")
    git(repo, "check-ref-format", grant["ref"])
    for commit in grant["merged"].values():
        ancestor(repo, commit, grant["base"])


class State:
    def __init__(self):
        self.grant = self.latest = None
        self.claims = {}
        self.attempts = {}

    def contributors(self):
        # A replacement grant cannot turn a previous implementer into an independent reviewer.
        attempts = self.attempts[self.grant["task"]]
        return {self.claims[self.grant["id"]]} | {self.claims[a["claim"]] for a in attempts}

    def check_limits(self, now):
        require(self.grant, "no active claim")
        attempts = self.attempts[self.grant["task"]]
        spent = attempts[-1]["spent_cents"] if attempts else 0
        repairs = max(0, sum(a["status"] == "fail" for a in attempts) - 1)
        require(repairs < 3, "three unsuccessful repairs — escalate")
        require(now < self.grant["expires"], "claim expired")
        require(spent < self.grant["limit_cents"], "spending budget exhausted")
        return {"grant": self.grant, "latest": self.latest, "repairs": repairs,
                "spent_cents": spent, "contributors": self.contributors()}

    def apply(self, event, now):
        kind = event.get("kind")
        if kind == "claim":
            validate_grant(event)
            if self.grant == event:
                self.check_limits(now)
                return False
            require(not self.grant, "an assignment is already active")
            require(event["id"] not in self.claims, "claim ID already used")
            self.grant, self.latest = event, None
            self.claims[event["id"]] = identity(event["owner"])
            self.attempts.setdefault(event["task"], [])
            self.check_limits(now)
            return True

        require(self.grant and event.get("claim") == self.grant["id"], "wrong or inactive claim")
        if kind == "revoke":
            require(set(event) == {"kind", "claim", "reason"} and text(event["reason"]),
                    "withdrawal needs a reason")
            self.grant = self.latest = None
            return True

        require(kind == "attempt" and set(event) == {
            "kind", "claim", "head", "status", "spent_cents", "evidence"
        }, "invalid attempt fields")
        oid(event["head"])
        require(event["status"] in ("pass", "fail", "blocked") and text(event["evidence"]),
                "invalid attempt result")
        attempts = self.attempts[self.grant["task"]]
        require(type(event["spent_cents"]) is int, "invalid spending")
        if event in attempts:
            return False
        limits = self.check_limits(now)
        require(event["spent_cents"] >= limits["spent_cents"], "spending cannot decrease")
        previous = [a for a in attempts if a["head"] == event["head"]]
        # A confirmed failure supersedes a pass, never the reverse. Reassignment
        # can repeat a successful evaluation only with a fresh evidence record.
        require(not any(a["status"] == "fail" for a in previous), "revision already failed")
        if event["status"] == "pass":
            require(all(a["evidence"] != event["evidence"] for a in previous),
                    "rechecking a revision requires fresh evidence")
        if previous and previous[-1]["status"] == "pass" and previous[-1]["claim"] == event["claim"]:
            require(previous[-1] == self.latest and event["status"] != "pass",
                    "revision already evaluated")
        attempts.append(event)
        self.latest = event
        return True


@contextmanager
def locked(path, write):
    flags = os.O_RDWR | os.O_APPEND | os.O_CREAT if write else os.O_RDONLY
    fd = os.open(path, flags | os.O_NOFOLLOW | os.O_NONBLOCK, 0o600)
    with os.fdopen(fd, "a+" if write else "r", encoding="utf-8") as file:
        meta = os.fstat(fd)
        require(stat.S_ISREG(meta.st_mode) and meta.st_nlink == 1
                and meta.st_uid == os.getuid() and meta.st_mode & 0o077 == 0,
                "use a private coordinator-owned journal")
        fcntl.flock(fd, fcntl.LOCK_EX if write else fcntl.LOCK_SH)
        file.seek(0)
        state = State()
        for line in file:
            require(line.endswith("\n"), "incomplete event")
            item = decode(line)
            require(set(item) == {"at", "event"} and type(item["at"]) is int
                    and isinstance(item["event"], dict), "invalid journal entry")
            require(state.apply(item["event"], item["at"]), "duplicate stored event")
        yield state, file


def record(path: Path, event: dict, repo: Path) -> None:
    require(not path.resolve().is_relative_to(repo.resolve()), "keep the journal outside the repo")
    with locked(path, True) as (state, file):
        now = int(time.time())
        changed = state.apply(event, now)
        # Always permit withdrawal and recording an adverse result.
        if event["kind"] == "claim" or event.get("status") == "pass":
            check_policy(repo, state.grant, state.contributors())
        if not changed:
            return
        if event["kind"] == "attempt":
            ancestor(repo, state.grant["base"], event["head"])
        file.write(json.dumps({"at": now, "event": event}, allow_nan=False) + "\n")
        file.flush()
        os.fsync(file.fileno())


def current(path: Path) -> dict:
    with locked(path, False) as (state, _):
        return state.check_limits(int(time.time()))
