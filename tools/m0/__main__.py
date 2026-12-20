"""Run from the root of the trusted checkout with python3 -I -B tools/m0."""
import argparse
from pathlib import Path
import subprocess
import sys

import scope
import verify


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="command", required=True)
    diff = commands.add_parser("scope", help="classify a committed change")
    diff.add_argument("base")
    diff.add_argument("head")
    checks = commands.add_parser("verify", help="run the trusted baseline")
    checks.add_argument("upstream", type=Path)
    args = parser.parse_args()
    if args.command == "scope":
        print(scope.inspect(Path.cwd(), args.base, args.head))
    elif args.command == "verify":
        verify.baseline(args.upstream)


if __name__ == "__main__":
    try:
        main()
    except (ValueError, OSError, subprocess.CalledProcessError) as error:
        print(f"BLOCKED — {error}", file=sys.stderr)
        sys.exit(1)
