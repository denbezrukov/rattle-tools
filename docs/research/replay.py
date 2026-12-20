"""Reproduce the corpus census, navigation spans, edit replay and graph experiment.

Run with Python 3.10+ and a local anthropics/rattle checkout containing PIN.
Only Git reads are used. No shell, build files or upstream scripts are executed.
"""
import csv
from itertools import product
from pathlib import Path
import re
import shlex
import subprocess
import sys
from typing import NamedTuple

HERE = Path(__file__).resolve().parent
PIN = "3237c1496bb7566637d2bacf51c67d8c984d4e56"
TESTS = "rattle/tests/"
DEMO = TESTS + "programs/separate/"
PREFIXES = (TESTS + "first_programs/", DEMO, TESTS + "prover/imports/")


def require(ok, message):
    if not ok:
        raise ValueError(message)


def inventory(root):
    def git(*args):
        return subprocess.check_output(
            ["git", "--no-replace-objects", "--no-lazy-fetch", "-C", root, *args]
        )

    def read(path):
        return git("cat-file", "blob", f"{PIN}:{path}")

    files = {}
    links = []
    core_size = 0
    for row in git("ls-tree", "-rlz", PIN, "--", *PREFIXES, "rattle/library/core/").split(b"\0"):
        if not row:
            continue
        meta, name = row.split(b"\t", 1)
        if not name.endswith((b".rt", b".antt")):
            continue
        mode, _, _, size = meta.split()
        path = name.decode()
        if path.startswith("rattle/library/core/"):
            if mode.startswith(b"100"):
                core_size += int(size)
        elif mode == b"120000":
            links.append(path)
        elif mode.startswith(b"100"):
            files[path] = read(path)
    rt = [data for path, data in files.items() if path.endswith(".rt")]
    antt = [data for path, data in files.items() if path.endswith(".antt")]
    require((len(rt), len(antt), len(links)) == (31, 15, 1), "Unexpected corpus membership")
    for prefix in PREFIXES:
        subset = {p: d for p, d in files.items() if p.startswith(prefix)}
        n = sum(p.endswith(".rt") for p in subset)
        print(prefix, n, "rt,", len(subset) - n, "antt,", sum(map(len, subset.values())), "bytes")
    print("Link excluded", *links)
    print("Core directory bytes", core_size)
    for group, data in (("rt", rt), ("antt", antt)):
        print(group, "files with CR", sum(b"\r" in x for x in data),
              "trailing space/tab", sum(bool(re.search(rb"[ \t]+$", x, re.M)) for x in data),
              "non-BMP", sum(any(ord(c) > 65535 for c in x.decode()) for x in data))
    for marker in (b"#![dialect(Rust)]", b"specs."):
        print(marker.decode(), "in", sum(marker in d for d in rt), "rt files")
    return files, read(DEMO + "edits.sh")


# Hand-reviewed locations at PIN, independent of the CSV's absolute offsets.
# Keys use one-based lines and zero-based UTF-8 byte columns.
LARGER_ROLES = {
    ("a/specs/Lib.antt", 8, 11): "Primary declaration",
    ("a/specs/Lib.antt", 9, 0): "Defining equation",
    ("a/src/lib.rt", 16, 31): "Use",
    ("a/src/lib.rt", 26, 31): "Use",
    ("b/proofs/Lib.antt", 9, 24): "Import",
    ("b/proofs/Lib.antt", 51, 73): "Use",
    ("b/specs/Lib.antt", 4, 28): "Re-export",
    ("b/src/lib.rt", 32, 35): "Use",
    ("c/specs/Lib.antt", 5, 24): "Import",
    ("c/specs/Lib.antt", 13, 33): "Use",
}


def reviewed_pairs():
    """Fixture expectations only. The product resolver must derive its own answers."""
    a = "programs/separate/a/src/lib.rt"
    proofs = "programs/separate/a/proofs/Lib.antt"
    imports = "prover/imports/src/lib.rt"
    limit = ("prover/imports/specs/Sizes.antt", 7, 11, "limit")
    primary, = [site for site, role in LARGER_ROLES.items() if role == "Primary declaration"]
    pairs = {
        ("definition", (a, 20, 4, "max")): (a, 25, 7, "max"),
        ("definition", (a, 26, 38, "x")): (a, 25, 11, "x"),
        ("definition", (imports, 58, 19, "bound")): limit,
        ("definition", (imports, 65, 29, "limit")): limit,
        ("definition", (imports, 72, 29, "limit")): (imports, 71, 12, "limit"),
        ("related_proof", (a, 25, 7, "max")): (proofs, 21, 4, "max"),
        ("related_proof", (a, 44, 11, "new")): (proofs, 24, 4, "impl-Tally-new"),
    }
    for (path, line, column), role in LARGER_ROLES.items():
        if role == "Use":
            source = ("programs/separate/" + path, line, column, "larger")
            pairs["definition", source] = ("programs/separate/" + primary[0], *primary[1:], "larger")
    return pairs


def navigation(files):
    with (HERE / "navigation.csv").open(newline="", encoding="utf-8") as handle:
        reader = csv.DictReader(handle)
        columns = [
            "relation", "source", "source_start", "source_end", "source_token",
            "target", "target_start", "target_end", "target_token",
        ]
        require(sorted(reader.fieldnames or []) == sorted(columns), "Unexpected navigation CSV header")
        rows = list(reader)
    expected = reviewed_pairs()
    for number, row in enumerate(rows, 2):
        require(None not in row and all(row.values()), f"Malformed navigation CSV row {number}")
        endpoints = []
        for side in ("source", "target"):
            path, token = row[side], row[side + "_token"]
            require(TESTS + path in files, f"Unknown {side} file on row {number}")
            data = files[TESTS + path]
            start, end = int(row[side + "_start"]), int(row[side + "_end"])
            require(0 <= start < end <= len(data) and data[start:end] == token.encode(),
                    f"Wrong {side} span on row {number}")
            line = data.count(b"\n", 0, start) + 1
            column = start - data.rfind(b"\n", 0, start) - 1
            endpoints.append((path, line, column, token))
        source, target = endpoints
        key = row["relation"], source
        require(expected.pop(key, None) == target,
                f"Unexpected navigation on row {number}: {key} -> {target}")
    require(not expected, f"Missing navigation examples: {list(expected)}")
    print("All 24 endpoints and 12 reviewed navigation relationships match the pinned fixtures")


def edits(raw):
    # The pinned file has ten literal edit records, one path alias and two
    # ANSI-C quoted arguments using only backslash-n. Parse them as data.
    text = raw.decode().replace("\\\n", "")
    text = re.sub(r"\$'([^']*)'", lambda m: "'" + m[1].replace("\\n", "\n") + "'", text)
    entries = re.split(r"^edit ", text, flags=re.M)
    require(len(entries) == 11 and "\na=a/src/lib.rt\n" in entries[0], "Unexpected edit list")
    for record in entries[1:]:
        title, path, *pairs = shlex.split(record)
        require(pairs and len(pairs) % 2 == 0, "Odd edit list")
        if path == "$a":
            path = "a/src/lib.rt"
        yield title, path, [(a.encode(), b.encode()) for a, b in zip(pairs[::2], pairs[1::2])]


class Site(NamedTuple):
    path: str
    offset: int
    line: int
    byte_column: int
    utf16_column: int


def sites(files):
    # This pinned fixture is LF-only. Whole-word search only locates candidate
    # spans. The roles of these ten occurrences were reviewed separately.
    for name, data in sorted(files.items()):
        for match in re.finditer(rb"\blarger\b", data):
            prefix = data[:match.start()]
            col = prefix.rsplit(b"\n", 1)[-1]
            yield Site(name, match.start(), prefix.count(b"\n") + 1, len(col),
                       len(col.decode().encode("utf-16-le")) // 2)


def replay(files, edit_list, plan):
    files = {p[len(DEMO):]: data for p, data in files.items() if p.startswith(DEMO)}
    baseline = list(sites(files))
    table = re.findall(r"^\| \[`([^`]+)`\]\([^)]+\) \| (\d+) \| (\d+) \| (\d+) \| ([^|]+) \|$",
                       plan.read_text(encoding="utf-8"), re.M)
    expected = [(p, int(line), int(col), int(u)) for p, line, col, u, _ in table]
    require(len(expected) == 10 and expected == [(p, l, c, u) for p, _, l, c, u in baseline],
            "Source sites and plan disagree")
    roles = {(p, int(line), int(col)): role for p, line, col, _, role in table}
    require(roles == LARGER_ROLES, "Source roles and plan disagree")
    print("Baseline matches the ten positions and roles in the plan")
    comparisons = moved = wire = byte_only = 0
    for title, path, replacements in edits(edit_list):
        # Like study.sh, start from the original for each edit and replace
        # only the first matching byte string for each successive pair.
        data = files[path]
        offsets = [site.offset for site in baseline]
        for old, new in replacements:
            start = data.index(old)
            end = start + len(old)
            for i, site in enumerate(baseline):
                if site.path != path:
                    continue
                require(
                    end <= offsets[i] or offsets[i] + len(b"larger") <= start,
                    "Edit touches a tracked site",
                )
                if end <= offsets[i]:
                    offsets[i] += len(new) - len(old)
            data = data[:start] + new + data[end:]
        fresh = list(sites({**files, path: data}))
        delta = positions = 0
        for before, after, offset in zip(baseline, fresh, offsets, strict=True):
            require((before.path, offset) == (after.path, after.offset),
                    f"Rebased offset disagrees with a fresh scan for {title}")
            changed = before.line != after.line or before.utf16_column != after.utf16_column
            delta += before.offset != offset
            positions += changed
            byte_only += before.offset != offset and not changed
            comparisons += 1
        moved += delta
        wire += positions
        print(f"{title} — {delta} byte offsets and {positions} line/UTF-16 positions moved")
    require((comparisons, moved, wire, byte_only) == (100, 9, 3, 6), "Unexpected movement")
    print(f"{comparisons} comparisons, {moved} offsets moved, {wire} positions moved, "
          f"{byte_only} byte-only changes")


def check_graphs():
    """Model dependencies only. No language-specific visibility or alias rules."""
    nodes = range(3)
    cases = misses = 0
    for mask in range(1 << 9):
        edges = {(a, b) for a, b in product(nodes, repeat=2) if mask & (1 << (3 * a + b))}
        for provider in nodes:
            # Every reachable node in a three-node graph has a simple path
            # of at most two edges, even if the graph has cycles.
            expected = {
                i for i in nodes
                if i == provider or (i, provider) in edges
                or any((i, j) in edges and (j, provider) in edges for j in nodes)
            }
            direct = {provider} | {i for i, j in edges if j == provider}
            visited = {provider}
            queue = [provider]
            while queue:
                dependency = queue.pop()
                for caller, dep in edges:
                    if dep == dependency and caller not in visited:
                        visited.add(caller)
                        queue.append(caller)
            require(visited == expected, f"Wrong reverse closure for {mask}, {provider}")
            cases += 1
            misses += direct != expected
    require((cases, misses) == (1536, 384), "Unexpected graph counts")
    print(f"{cases} graph cases, {misses} direct-only misses, zero transitive misses")


if __name__ == "__main__":
    if len(sys.argv) != 2:
        raise SystemExit("Usage: python3 replay.py /path/to/anthropics/rattle")
    files, edit_list = inventory(Path(sys.argv[1]))
    navigation(files)
    replay(files, edit_list, HERE.parent / "plan.md")
    check_graphs()
