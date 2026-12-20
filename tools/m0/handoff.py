"""Check a coordinator's attestations. No identity authentication or remote writes."""
from pathlib import Path
import subprocess

import journal
from journal import text
from scope import PAIR, PIN, clean, git, inspect, require

REPOSITORY = "denbezrukov/rattle-tools"
MAINTAINER = "denbezrukov"


def observations(grant, head, rows):
    expected = {**grant["checks"], "M0 gate": "success"}
    require(isinstance(rows, list), "missing checks")
    for row in rows:
        require(isinstance(row, dict) and set(row) == {
            "head", "name", "source", "status", "count", "observed", "command", "evidence"
        }, "malformed check")
        name = row["name"]
        require(text(name) and name in expected, "unknown or duplicate check")
        require(row["head"] == head and row["source"] == grant["verifier"],
                f"stale or untrusted check {name}")
        require(type(row["count"]) is int and row["count"] > 0 and row["status"] == "pass"
                and row["observed"] == expected.pop(name) and text(row["command"])
                and text(row["evidence"]), f"missing positive evidence for {name}")
    require(not expected, f"missing checks {sorted(expected)}")


def decisions(grant, head, evidence):
    author = evidence.get("author")
    require(text(author), "missing PR author")
    contributors = {grant["owner"].casefold(), author.casefold()}
    review = evidence.get("review")
    require(isinstance(review, dict) and set(review) == {
        "head", "reviewer", "behavior", "quality", "blockers", "evidence"
    } and review["head"] == head and text(review["reviewer"])
            and review["reviewer"].casefold() not in contributors
            and review["behavior"] == review["quality"] == "pass"
            and review["blockers"] == [] and text(review["evidence"]),
            "independent review incomplete or stale")
    approval = evidence.get("approval")
    require(isinstance(approval, dict) and set(approval) == {
        "head", "login", "type", "state", "evidence"
    } and approval["head"] == head and approval["type"] == "User"
            and approval["login"] == MAINTAINER and MAINTAINER not in contributors
            and approval["state"] == "APPROVED" and text(approval["evidence"]),
            "current independent human approval required")


def check_target(repo, base):
    clean(repo)
    require(git(repo, "rev-parse", "HEAD") == base, "stale trusted base")
    try:
        target = git(repo, "show-ref", "--hash", "--verify", "refs/remotes/origin/main")
    except subprocess.CalledProcessError:
        raise ValueError("fetch the current target before handoff") from None
    require(target == base, "fetched target changed")


def check(repo: Path, journal_path: Path, ref: str, evidence: dict) -> None:
    require(not journal_path.resolve().is_relative_to(repo.resolve()), "keep the journal outside the repo")
    state = journal.current(journal_path)
    grant, attempt = state["grant"], state["latest"]
    require(attempt and attempt["status"] == "pass", "no passing attempt")
    require(ref == grant["ref"], "candidate ref differs from the grant")
    check_target(repo, grant["base"])
    git(repo, "check-ref-format", ref)
    head = git(repo, "show-ref", "--hash", "--verify", ref)
    base = grant["base"]
    require(attempt["head"] == head, "candidate head changed")
    binding = {
        "repository": REPOSITORY, "target": "main", "ref": ref, "base": base,
        "head": head, "integrated": head, "claim": grant["id"], "attempt": attempt["evidence"],
        "policy": base, "fixtures": base, "upstream": PIN,
    }
    require(set(evidence) == binding.keys() | {"author", "environment", "checks", "review", "approval"}
            and all(evidence[k] == v for k, v in binding.items()) and text(evidence["environment"]),
            "missing or stale run identity")
    inspect(repo, base, head, set(grant["paths"]))
    for path, blob in PAIR.items():
        require(git(repo, "ls-tree", head, "--", path) == f"100644 blob {blob}\t{path}",
                "missing or changed pilot fixture")
    observations(grant, head, evidence["checks"])
    decisions(grant, head, evidence)
    check_target(repo, base)
    require(journal.current(journal_path) == state
            and git(repo, "show-ref", "--hash", "--verify", ref) == head,
            "state changed during handoff")
