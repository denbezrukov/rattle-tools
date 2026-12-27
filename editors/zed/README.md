# Rattle Tools for Zed

Use this development build with a private Zed profile and a disposable copy
of `src/lib.rt` and `specs/Lib.antt`. It colors both languages and requests
definitions, member suggestions and structural diagnostics from one local
server. This version supports one explicit pair. It performs no proof
checking, workspace discovery, formatting or automatic fixes.

## Open the sample

Use Python 3.11 or newer. The tested setup uses Linux x86-64,
Zed 1.33.0 Stable or 1.34.0 Preview and Python 3.13.5. Build the matching
`rattle-tools` 0.1.0 server and the extension from the same revision.
Keep the executable outside the package. Use a trusted local build or
verify the archive before running its scripts.
The checksums inside the package can detect accidental changes.

Use a trusted Python installation outside the package. Its resolved path
must be at most 119 bytes and contain no whitespace. The launcher uses
this path in its interpreter line. Keep that installation available.
The server and trial paths may contain spaces.

From the package directory, supply an absolute path to the executable
and a new directory in a private location outside any existing project.
The profile needs a filesystem that permits running local scripts.

```sh
python3 -I -B trial.py "/absolute/path/to/rattle-tools" "$HOME/rattle-zed-trial"
```

Disconnect the network for this trial. Check the two files in `pair`.
Run the printed `zed --user-data-dir` command. Keep the folder in
Restricted Mode to use only the grammars.
Grant trust only to this copy if you want to start the server. Open
`src/lib.rt` and `specs/Lib.antt` from the project panel.

Use **Go to Definition** on `larger` on line 26 of the Rattle file. The
declaration is on line 8 in AnTT. Delete both lines defining `larger`
without saving. The caller should report two missing members. Undo to
restore the target. For a suggestion, replace `specs.larger x y }` on
line 26 with `specs.}`. With the caret after the dot, request completions.
Accepting the current suggestion should insert just `larger`.

### Refresh an open suggestion

**After changing either file or restarting the server, press Ctrl+Space
and wait for the new list.** Check the name before accepting it. Pressing
Enter while the list is closed can insert a newline.

In a new trial profile, Ctrl+Space dismisses a visible completion menu
in a full `.rt` editor before asking for suggestions again. The rule
in `profile/config/keymap.json` applies to any completion in that view.
It leaves other file types and existing profiles alone. If you have an
older profile or your system captures Ctrl+Space, press Escape and run
**Show Completions** from the command palette.

Zed can still insert an obsolete item if you accept it directly after a
background edit or restart. Another edit can also invalidate the new list.
Keep automatic completion on. With it off, a delayed item can replace a
new prefix. The reminder next to the name is only a label.
Zed’s [extension API](https://github.com/zed-industries/zed/blob/3b41dc26161f439597e42a189131869c46775d8c/crates/extension_api/wit/since_v0.6.0/extension.wit)
has no hook to reject a visible item before insertion.

## Use only the private profile

Use this profile only for its disposable sample. A trusted Zed project
can select an executable before Zed asks the extension for a command.
The extension cannot prevent that launch. Keep it out of your regular
profile and do not open other folders in the trial.

When Zed asks for the command, the extension checks the current
`lsp.rattle-tools.binary` settings. It refuses an explicit path, arguments
different from `["lsp", "--pair"]` or any extra environment variables.
The check covers only settings visible at that point. If an override
is reported, quit Zed and create a fresh profile with `trial.py`.
Do the same if the settings cannot be read. Leave the binary setting
unset.

The preparation step copies only the reviewed pair. It keeps both the
server path and the expected root in the profile’s extension work
directory. Zed runs a private copy of `launch.py` there with the absolute
Python interpreter from setup. Isolated mode, disabled site imports and
disabled bytecode writes apply on each launch. The launcher checks its
working directory and starts one local server. Both commands take the
fixed arguments `lsp --pair`. Neither uses a shell or downloads a server.
The profile keeps Auto Save off, excludes local Zed settings
from scanning and gives mixed case `.core.antt` endings to Plain Text.
These exclusions cannot guarantee a trusted command in another worktree.

## Check a startup warning

The launcher checks the actual reply to Zed’s initialize request.
It expects `rattle-tools` 0.1.0, UTF-16 positions, full document changes,
definition support and completion after a dot. A mismatch triggers one
warning after initialization. For example, if the server omits completion,
Zed can still color the files and follow definitions. The notice can
disappear after a few seconds. A version match alone cannot identify
a compatible build.

- If you see a warning, restore the matching executable and run
  **Restart Language Server** from the command palette. Repeat the jump
  and the dot test.
- If startup fails, click the error in the status bar. Check the server
  path, execute permission and Python installation. Run `trial.py` with
  a fresh directory if you moved the server, interpreter or sample.

The launcher forwards the original messages. During startup it accepts
UTF-8 JSON with up to 8 KiB of headers and 1 MiB per body. After Zed
sends `initialized`, it copies the streams without inspecting documents.
It keeps no transcript.

Once the launcher reads the end of Zed’s input or detects a broken pipe
while writing to the server, it allows up to three seconds for final
replies. A stalled server can delay detection. If the exchange finishes,
the launcher returns the server’s exit code or, for termination by a
signal, 128 plus the signal number. Keep the server, settings and test
tools outside the pair. Exit this Zed instance before removing the
private directory.

## Build offline

Stage the tools and sources first, including locked Cargo dependencies
for the root workspace and the separate `editors/zed/Cargo.toml` workspace.
Use Rust 1.100.1 with the `wasm32-wasip2` standard library, rustfmt and
Clippy. Keep the default Wasm component linker. The adapter is a component,
while the two grammar modules use the core Wasm format.

The grammar build uses Git, tar, a native C compiler, Node.js 24.22.3,
Tree-sitter CLI 0.27.3 and WASI SDK 34.0 (Clang 23.1.0). Use trusted
local Git repositories containing these revisions.

| Grammar | Source | Revision |
| --- | --- | --- |
| Rattle | [IVRZ-da/tree-sitter-rattle](https://github.com/IVRZ-da/tree-sitter-rattle) | `3ca2061cbe8233fb4fdb7d830417c1709bb6400a` |
| AnTT | [anthropics/rattle](https://github.com/anthropics/rattle) under `antt/editors/tree-sitter` | `3237c1496bb7566637d2bacf51c67d8c984d4e56` |

Set `IVRZ_REPO`, `RATTLE_REPO` and `WASI_SDK_PATH` to absolute local
directories. Export `WASI_SDK_PATH`. From the Rattle Tools repository root,
run these commands with network access disabled.

```sh
set -eu
out=$(mktemp -d "${TMPDIR:-/tmp}/rattle-zed.XXXXXXXX")
out=$(cd "$out" && pwd -P)
export CARGO_TARGET_DIR="$out/target"
cargo build --offline --locked --release -p rattle-tools --bin rattle-tools
cd editors/zed
cargo test --locked --offline
cargo fmt --all -- --check
cargo clippy --locked --offline --all-targets -- -D warnings
cargo build --locked --offline --release --target wasm32-wasip2
sh grammars/build.sh "$IVRZ_REPO" "$RATTLE_REPO" "$out/grammars"
python3 -I -B scripts/stage.py \
    "$out/target/wasm32-wasip2/release/rattle_tools_zed.wasm" \
    "$out/grammars" "$out/package"
python3 -I -B tests/launcher.py "$out/package" -v
cd "$out/package"
python3 -I -B trial.py "$out/target/release/rattle-tools" "$out/trial"
```

The manifest pins describe the sources. The ordinary development installer
would miss the local patches. Use the staged package, which contains both
grammars, their notices, the queries and one adapter built with
`zed_extension_api` 0.7.0. Zed registers Rattle Tools 0.1.0 and maps
Rattle to `rattle` and AnTT to `antt` in a single server session.

## Verify the boundaries

The grammar script generates both parsers at ABI 15 and runs both upstream
test suites. The Rattle patch exposes an inner node for the AnTT layer,
including whitespace. The separate tree patch adds only the four inner
nodes expected by the first upstream test. See `grammars/NOTICE` for
origins and licenses. The script runs `tests/regions.py` against the LF
sample and eight more cases. It checks the byte intervals [358, 427)
and [722, 751) and rejects both whole blocks.

The launcher tests use a temporary private profile and a local test
server. They exercise fragmented messages, corrected requests, shutdown
with the client pipe still open, a final reply during an edit, incompatible
replies and the quiet control.

For the desktop checks, follow the [editor runbook](https://github.com/denbezrukov/rattle-tools/blob/52bad1c61dd116e5495747aa7d7cf3c29437163a/docs/testing/m1-editors.md).
Use a new private trial for each test. To use the test relay,
prepare it outside the pair, pass its absolute path to `trial.py` and set
its private configuration’s workspace to the new `pair` directory before
starting Zed. Keep raw protocol captures private. Zed may end the relay
before it records `exit`. Report incomplete sessions separately.

This trial leaves standard profile installation, trusted project overrides,
rejection of stale suggestions and macOS arm64 qualification open. During
a restart Zed can briefly show a check mark before fresh errors arrive.
Wait for the new results. This package is for local evaluation only.
