"""Assemble the local Zed package from reviewed, offline build outputs."""

import argparse
import hashlib
import os
from pathlib import Path
import shutil

ROOT = Path(__file__).resolve().parents[1]
FIXTURES = ROOT.parents[1] / "fixtures/m1"


def check_wasm(path, version, marker):
    data = path.read_bytes()
    if data[:8] != b"\0asm" + version or marker not in data:
        raise ValueError(f"Unexpected Wasm format or identity in {path}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("adapter", type=Path, help="rattle_tools_zed.wasm")
    parser.add_argument("grammars", type=Path, help="output of grammars/build.sh")
    parser.add_argument("package", type=Path, help="new directory")
    args = parser.parse_args()
    check_wasm(args.adapter, b"\r\0\1\0", b"zed:api-version\0\0\0\7\0\0")
    for lang in ("rattle", "antt"):
        check_wasm(args.grammars / f"{lang}.wasm", b"\1\0\0\0", f"tree_sitter_{lang}".encode())

    out = args.package
    out.mkdir(mode=0o700)
    extension = out / "extension"
    extension.mkdir()
    shutil.copyfile(args.adapter, extension / "extension.wasm")
    shutil.copyfile(ROOT / "extension.toml", extension / "extension.toml")
    grammar = extension / "grammars"
    grammar.mkdir()
    for lang in ("rattle", "antt"):
        shutil.copyfile(args.grammars / f"{lang}.wasm", grammar / f"{lang}.wasm")
        name = Path("languages") / lang
        (extension / name).mkdir(parents=True)
        for file in ("config.toml", "highlights.scm"):
            shutil.copyfile(ROOT / name / file, extension / name / file)
    injections = "languages/rattle/injections.scm"
    shutil.copyfile(ROOT / injections, extension / injections)
    for file in ("LICENSE.antt", "NOTICE.antt", "LICENSE.rattle", "NOTICE",
                 "interior.patch", "tree-review.patch"):
        shutil.copyfile(ROOT / "grammars" / file, grammar / file)

    for file in ("a/src/lib.rt", "a/specs/Lib.antt", "LICENSE", "NOTICE"):
        destination = out / "sample" / file
        destination.parent.mkdir(exist_ok=True, parents=True)
        shutil.copyfile(FIXTURES / file, destination)
    shutil.copyfile(ROOT / "README.md", out / "README.md")
    for script in ("trial.py", "launch.py"):
        shutil.copyfile(ROOT / "scripts" / script, out / script)
    with (out / "SHA256SUMS").open("x", encoding="utf-8") as sums:
        for path in sorted(out.rglob("*"), key=lambda item: item.as_posix()):
            if path.is_file() and path.name != "SHA256SUMS":
                digest = hashlib.sha256(path.read_bytes()).hexdigest()
                print(digest, path.relative_to(out).as_posix(), sep="  ", file=sums)
    print("Created", out)


if __name__ == "__main__":
    os.umask(0o077)
    try:
        main()
    except (OSError, ValueError) as error:
        raise SystemExit(str(error)) from error
