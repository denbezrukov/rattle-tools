"""Run from the root of the trusted checkout with python3 -I -B tools/m0."""
import argparse
from pathlib import Path
import subprocess
import sys

import handoff
import journal
import rehearse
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
    record = commands.add_parser("record", help="append one coordinator event from stdin")
    record.add_argument("journal", type=Path)
    review = commands.add_parser("handoff", help="check the coordinator's evidence from stdin")
    review.add_argument("journal", type=Path)
    review.add_argument("ref")
    trial = commands.add_parser("rehearse", help="run the local failure scenarios")
    trial.add_argument("upstream", type=Path)
    args = parser.parse_args()
    if args.command in {"scope", "record", "handoff"}:
        scope.require(Path.cwd() == verify.ROOT == Path(scope.git(verify.ROOT, "rev-parse", "--show-toplevel")),
                      "run from the checkout root containing this M0 tool")
    if args.command == "scope":
        print(scope.inspect(Path.cwd(), args.base, args.head))
    elif args.command == "verify":
        verify.baseline(args.upstream)
    elif args.command == "record":
        event = journal.decode(sys.stdin.read())
        journal.record(args.journal, event, Path.cwd())
        print("Recorded or already present")
        if event["kind"] == "attempt":
            state = journal.current(args.journal)
            latest = state["latest"]
            scope.require(latest and latest["claim"] == event["claim"], "assignment changed after recording")
            print(f"Current result {latest['status']} at {latest['head']}")
            print(f"Failed repairs {state['repairs']}/3, spent {state['spent_cents']} cents")
    elif args.command == "handoff":
        handoff.check(Path.cwd(), args.journal, args.ref, journal.decode(sys.stdin.read()))
        print("Local records agree. A human must confirm live settings and perform the merge.")
    elif args.command == "rehearse":
        rehearse.run(args.upstream)


if __name__ == "__main__":
    try:
        main()
    except (ValueError, OSError, subprocess.CalledProcessError) as error:
        print(f"BLOCKED — {error}", file=sys.stderr)
        sys.exit(1)
