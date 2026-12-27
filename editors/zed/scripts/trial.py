"""Prepare a private Zed profile and a disposable copy of the reviewed pair."""

import argparse
import hashlib
import json
import os
from pathlib import Path
import shlex
import shutil
import sys

PACKAGE = Path(__file__).resolve().parent
SOURCES = ("src/lib.rt", "specs/Lib.antt")

# A second request alone leaves the old item selectable. Zed dispatches the
# repeated Ctrl+Space to the next binding, normally Show Completions.
KEYMAP = [{
    "context": "Editor && mode == full && extension == rt && showing_completions",
    "bindings": {"ctrl-space": ["workspace::SendKeystrokes", "escape ctrl-space"]},
}]

SETTINGS = {
    "auto_update": False,
    "granted_extension_capabilities": [],
    "auto_install_extensions": {"html": False},
    "auto_update_extensions": {"rattle-tools": False},
    "suggest_extensions": False,
    "telemetry": {"diagnostics": False, "metrics": False},
    "disable_ai": True,
    "show_edit_predictions": False,
    "show_completions_on_input": True,
    "completions": {"words": "disabled"},
    "restore_on_startup": "none",
    "session": {"trust_all_worktrees": False},
    "autosave": "off",
    "format_on_save": "off",
    "preview_tabs": {"enabled": False},
    "languages": {
        "Rattle": {"language_servers": ["rattle-tools"]},
        "AnTT": {"language_servers": ["rattle-tools"]},
    },
    "file_types": {"Plain Text": ["*.[cC][oO][rR][eE].[aA][nN][tT][tT]"]},
    # Retain Zed 1.33's default exclusions and keep project settings out.
    "file_scan_exclusions": [
        "**/.git", "**/.svn", "**/.hg", "**/.jj", "**/.sl", "**/.repo",
        "**/CVS", "**/.DS_Store", "**/Thumbs.db", "**/.classpath", "**/.settings",
        "**/.zed", "**/.zed/settings.json",
    ],
}


def verify_package():
    # Detect accidental changes to a trusted archive before making the profile.
    files = {
        "README.md", "trial.py", "launch.py", "sample/LICENSE", "sample/NOTICE",
        "extension/extension.toml", "extension/extension.wasm",
        "extension/languages/rattle/injections.scm",
    }
    files.update("sample/a/" + name for name in SOURCES)
    files.update("extension/grammars/" + name for name in (
        "LICENSE.antt", "NOTICE.antt", "LICENSE.rattle", "NOTICE",
        "interior.patch", "tree-review.patch", "antt.wasm", "rattle.wasm",
    ))
    for lang in ("rattle", "antt"):
        files.add(f"extension/languages/{lang}/config.toml")
        files.add(f"extension/languages/{lang}/highlights.scm")

    for path in (PACKAGE / "extension").rglob("*"):
        name = path.relative_to(PACKAGE).as_posix()
        if path.is_symlink() or (not path.is_dir() and name not in files):
            raise ValueError(f"Unexpected extension entry {name}")
    expected = []
    for name in sorted(files):
        path = PACKAGE / name
        if not path.is_file() or path.resolve(strict=True) != path:
            raise ValueError(f"Invalid package path {name}")
        expected.append(f"{hashlib.sha256(path.read_bytes()).hexdigest()}  {name}")
    sums = PACKAGE / "SHA256SUMS"
    if sums.is_symlink() or sums.read_text(encoding="utf-8").splitlines() != expected:
        raise ValueError("Incomplete or modified package. Extract a verified archive again.")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path, help="trusted absolute path to rattle-tools")
    parser.add_argument("directory", type=Path, help="new directory outside any project")
    args = parser.parse_args()
    if not args.server.is_absolute():
        raise ValueError("Use an absolute server path")
    server = args.server.resolve(strict=True)
    if not server.is_file() or not os.access(server, os.X_OK) or server.is_relative_to(PACKAGE):
        raise ValueError("Select an executable outside the package")

    parent = args.directory.parent.resolve(strict=True)
    dest = parent / args.directory.name
    if dest.is_relative_to(PACKAGE) or any(os.path.lexists(p / ".zed") for p in dest.parents):
        raise ValueError("Choose a fresh directory outside the package and project settings")
    if any(not str(p).isprintable() for p in (dest, server)):
        raise ValueError("Use paths without control characters")
    # Pin this interpreter in a private executable. A shebang cannot quote
    # paths with spaces, and some kernels limit the entire line to 127 bytes.
    python = Path(sys.executable).resolve(strict=True)
    shebang = f"#!{python} -ISB\n".encode()
    if (len(shebang) > 127 or not str(python).isprintable()
            or any(c.isspace() for c in str(python)) or python.is_relative_to(PACKAGE)):
        raise ValueError("Use a trusted Python outside the package with a short, space-free path")
    verify_package()
    dest.mkdir(mode=0o700)
    profile = dest / "profile"
    pair = dest / "pair"
    for name in SOURCES:
        (pair / name).parent.mkdir(parents=True)
        shutil.copyfile(PACKAGE / "sample/a" / name, pair / name)
    extension = profile / "extensions"
    shutil.copytree(PACKAGE / "extension", extension / "installed/rattle-tools")
    work = extension / "work/rattle-tools"
    work.mkdir(parents=True)
    launcher = work / "launch"
    launcher.write_bytes(shebang + (PACKAGE / "launch.py").read_bytes())
    launcher.chmod(0o700)
    (work / "pair.txt").write_text(f"{pair}\n{launcher}\n", encoding="utf-8")
    (work / "server.txt").write_text(f"{server}\n", encoding="utf-8")
    config = profile / "config"
    config.mkdir()
    for name, value in (("settings.json", SETTINGS), ("keymap.json", KEYMAP)):
        (config / name).write_text(json.dumps(value, indent=2) + "\n", encoding="utf-8")
    print("Review the two files before granting trust. Open only this pair in this profile.")
    print(shlex.join(["zed", "--user-data-dir", str(profile), "--new", str(pair)]))


if __name__ == "__main__":
    os.umask(0o077)
    try:
        main()
    except (OSError, ValueError, RuntimeError) as error:
        raise SystemExit(str(error)) from error
