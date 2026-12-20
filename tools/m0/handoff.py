"""Check a coordinator's attestations. No identity authentication or remote writes."""
from pathlib import Path
import subprocess

import journal
from journal import identity, text
from scope import PAIR, PIN, git, inspect, require, trusted_base

REPOSITORY = "denbezrukov/rattle-tools"
MAINTAINER = "denbezrukov"


def bound(record, binding, fields):
    """Each observation must identify the change it actually assessed."""
    return (isinstance(record, dict) and record.keys() == binding.keys() | fields
            and all(record[key] == value for key, value in binding.items()))


def observations(grant, run, rows):
    expected = {**grant["checks"], "M0 gate": "success"}
    require(isinstance(rows, list), "missing checks")
    for row in rows:
        require(bound(row, run, {"name", "source", "status", "count", "observed",
                                "command", "evidence"}), "malformed or stale check")
        name = row["name"]
        require(text(name) and name in expected, "unknown or duplicate check")
        require(row["source"] == grant["verifier"], f"untrusted check {name}")
        require(type(row["count"]) is int and row["count"] > 0 and row["status"] == "pass"
                and row["observed"] == expected.pop(name) and text(row["command"])
                and text(row["evidence"]), f"missing positive evidence for {name}")
    require(not expected, f"missing checks {sorted(expected)}")


def decisions(owners, change, evidence):
    author = evidence.get("author")
    require(text(author), "missing PR author")
    contributors = owners | {identity(author)}
    review = evidence.get("review")
    require(bound(review, change, {"reviewer", "behavior", "quality", "blockers", "evidence"})
            and identity(review["reviewer"]) not in contributors
            and review["behavior"] == review["quality"] == "pass"
            and review["blockers"] == [] and text(review["evidence"]),
            "independent review incomplete or stale")
    approval = evidence.get("approval")
    require(bound(approval, change, {"login", "type", "state", "evidence"})
            and approval["type"] == "User"
            and approval["login"] == MAINTAINER and MAINTAINER not in contributors
            and approval["state"] == "APPROVED" and text(approval["evidence"]),
            "current independent human approval required")


def check_target(repo, base):
    trusted_base(repo, base)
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
    journal.check_policy(repo, grant, state["contributors"])
    head = git(repo, "show-ref", "--hash", "--verify", ref)
    base = grant["base"]
    require(attempt["head"] == head, "candidate head changed")
    change = {"claim": grant["id"], "base": base, "head": head}
    run = {**change, "attempt": attempt["evidence"]}
    binding = {
        **run, "repository": REPOSITORY, "target": "main", "ref": ref, "integrated": head,
        "policy": base, "fixtures": base, "upstream": PIN,
    }
    require(bound(evidence, binding, {"author", "environment", "checks", "review", "approval"})
            and text(evidence["environment"]),
            "missing or stale run identity")
    inspect(repo, base, head, set(grant["paths"]))
    for path, blob in PAIR.items():
        require(git(repo, "ls-tree", head, "--", path) == f"100644 blob {blob}\t{path}",
                "missing or changed pilot fixture")
    observations(grant, run, evidence["checks"])
    decisions(state["contributors"], change, evidence)
    check_target(repo, base)
    require(journal.current(journal_path) == state
            and git(repo, "show-ref", "--hash", "--verify", ref) == head,
            "state changed during handoff")
