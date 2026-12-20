"""Inspect Git objects from an operator-controlled base without running a candidate."""
import os
from pathlib import Path
import re
import subprocess

PIN = "3237c1496bb7566637d2bacf51c67d8c984d4e56"
PAIR = {
    "fixtures/m1/a/src/lib.rt": "c036b08b5dd022f51c2407de0084afdebe561ef9",
    "fixtures/m1/a/specs/Lib.antt": "40da35cf50d32c965fb98c8b64a2a478716e3cf9",
}
PROTECTED = (".github", "tools", "docs/factory", "docs/research", "docs/superpowers",
             "docs/plan.md", "CODEOWNERS", "docs/CODEOWNERS")


def require(ok, reason):
    if not ok:
        raise ValueError(reason)


def isolated() -> dict[str, str]:
    """Keep local commands away from caller Git paths, templates and credentials."""
    return {"PATH": os.environ["PATH"], "LC_ALL": "C", "GIT_ALLOW_PROTOCOL": "file",
            "GIT_CONFIG_GLOBAL": os.devnull, "GIT_CONFIG_NOSYSTEM": "1",
            "GIT_TERMINAL_PROMPT": "0"}


def git(repo: Path, *args: str) -> str:
    """Use only the named repository, never a caller's index or replacement objects."""
    return subprocess.check_output(
        ["git", "--no-replace-objects", "--no-lazy-fetch", "-C", repo,
         "-c", "core.hooksPath=/dev/null", *args],
        env=isolated(),
        stderr=subprocess.PIPE,
    ).decode("utf-8").rstrip("\n")


def oid(value: str) -> str:
    require(isinstance(value, str) and re.fullmatch("[0-9a-f]{40}", value), "full Git ID required")
    return value


def ancestor(repo: Path, base: str, head: str) -> None:
    try:
        git(repo, "merge-base", "--is-ancestor", oid(base), oid(head))
    except subprocess.CalledProcessError:
        raise ValueError("expected ancestor missing from Git history") from None


def protected(path: str) -> bool:
    return path.split("/")[-1] == "AGENTS.md" or any(
        path == name or path.startswith(name + "/") for name in PROTECTED
    )


def trusted_base(repo: Path, expected: str | None = None) -> str:
    require(not git(repo, "--no-optional-locks", "status", "--porcelain", "--untracked-files=all",
                    "--ignore-submodules=none"), "trusted checkout must be clean")
    head = git(repo, "rev-parse", "HEAD")
    require(expected is None or head == oid(expected), "stale trusted base")
    return head


def inspect(repo: Path, base: str, head: str, allowed: set[str] | None = None) -> str:
    trusted_base(repo, base)
    require(git(repo, "cat-file", "-t", oid(head)) == "commit", "candidate must be a commit")
    ancestor(repo, base, head)
    # --no-renames exposes the removed path too. NUL separation preserves arbitrary filenames.
    raw = git(repo, "diff", "--raw", "--no-abbrev", "--no-renames", "--no-ext-diff",
              "--ignore-submodules=none", "-z", base, head, "--")
    require(raw, "empty change")
    fields = iter(raw.removesuffix("\0").split("\0"))
    paths = set()
    for entry, path in zip(fields, fields, strict=True):
        require(path.isprintable(), "unsupported control character in path")
        _, mode, _, blob, _ = entry.split()
        require(mode in ("100644", "100755", "000000"), "only regular files are supported")
        if path.startswith("fixtures/m1/a/"):
            require(mode == "100644" and PAIR.get(path) == blob, "wrong pinned fixture")
        paths.add(path)
    if paths & PAIR.keys():
        require(PAIR.keys() <= paths, "both pinned fixtures must land together")
    policy = {p for p in paths if protected(p)}
    if policy:
        require(allowed is None and not paths - policy - {"README.md"},
                "protected changes need a separate policy review")
        return "policy-review"
    if allowed is not None:
        require(paths <= allowed, "change outside approved paths")
    return "product"
