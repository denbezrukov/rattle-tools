"""Compare actual Tree-sitter injection captures with byte offsets in the LF fixture."""

import argparse
import hashlib
from pathlib import Path
import re
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[1]
FIXTURE = ROOT.parents[1] / "fixtures/m1/a/src/lib.rt"
QUERY = ROOT / "languages/rattle/injections.scm"
CAPTURE = re.compile(
    r"capture: \d+ - injection\.content, start: \((\d+), (\d+)\), end: \((\d+), (\d+)\)"
)


def collect(grammar, query, source):
    offsets = [0]
    for line in source.splitlines(keepends=True):
        offsets.append(offsets[-1] + len(line))
    with tempfile.TemporaryDirectory() as tmp:
        path = Path(tmp) / "example.rt"
        path.write_bytes(source)
        output = subprocess.check_output(
            ["tree-sitter", "query", "--grammar-path", grammar, "--captures", query, path],
            cwd=grammar, encoding="utf-8",
        )
    for y, x, end_y, end_x in CAPTURE.findall(output):
        yield offsets[int(y)] + int(x), offsets[int(end_y)] + int(end_x)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("grammar", type=Path, help="generated Rattle grammar directory")
    parser.add_argument("--query", type=Path, default=QUERY)
    args = parser.parse_args()
    source = FIXTURE.read_bytes()
    lines = (ROOT / "tests/regions.txt").read_text(encoding="utf-8").splitlines()
    if lines[1] != "# sha256 " + hashlib.sha256(source).hexdigest():
        raise SystemExit("fixture changed")
    cases = {}
    for line in lines:
        if line.startswith("#"):
            continue
        name, *numbers = line.split()
        lo, hi, left, right = map(int, numbers)
        if (lo, hi) != (left + 1, right - 1) or source[left:lo] + source[hi:right] != b"{}":
            raise SystemExit(f"bad control for {name}")
        if name in cases:
            raise SystemExit(f"duplicate entry for {name}")
        cases[name] = (lo, hi), (left, right)
    if list(cases) != ["best", "max"]:
        raise SystemExit("expected best and max")

    # Preserve the fixed fixture as a prefix and check recovery with the same parser.
    extra = []
    for i, body in enumerate([
        " b'}' ", " {- } {- { -} -} x ", " «a}b» ", ' "}" ', " -- }\n   x ",
        " b'.b'{' }\n", " 🦀 λ y ", " b'",
    ]):
        source += f"\nfn test{i}() -> u8\n    ensures {{".encode()
        lo = len(source)
        source += body.encode()
        extra.append((lo, len(source)))
        source += b"}\n{ 0 }\n"
    actual = list(collect(args.grammar.resolve(), args.query.resolve(), source))
    for name, (interior, block) in cases.items():
        print(name, "expected", interior, "rejected", block)
    wrong = [block for _, block in cases.values() if block in actual]
    if wrong:
        raise SystemExit(f"captured host delimiters {wrong}")
    for span in [inner for inner, _ in cases.values()] + extra:
        if actual.count(span) != 1:
            raise SystemExit(f"expected exactly one capture for {span}, got {actual}")
    print("Both interiors and eight recovery cases passed")


if __name__ == "__main__":
    main()
