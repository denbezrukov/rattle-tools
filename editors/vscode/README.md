# Rattle Tools for VS Code

Use this development extension to follow a contract from `src/lib.rt` into
`specs/Lib.antt`, complete a public specification member, and see structural
errors as you edit. The server understands this one local pair. It does
no proof checking, workspace discovery, formatting or automatic fixes.

## Try it offline

Use a fresh desktop profile. If replacing an earlier development VSIX,
use an empty extensions directory too. These builds share a version.
This profile associates `.rt` with Rattle
(including files the built-in R support might otherwise take), `.antt` with
surface AnTT, and `.core.antt` with plain text. Ordinary `.rs` files keep
their existing handler. Coloring works without a server.

1. From the repository root, build the matching server with
   `cargo build --release --locked --offline -p rattle-tools --bin rattle-tools`.
   Install a private copy outside the folder you open. Cargo may keep a
   second hard link in its build tree. On Linux or macOS you can use the
   following commands with a trusted build and a temporary directory
   outside the project. Keep the printed path for step 3.

   ```sh
   set -eu
   folder=$(mktemp -d)
   folder=$(cd "$folder" && pwd -P)
   install -m 700 target/release/rattle-tools "$folder/rattle-tools"
   printf '%s\n' "$folder/rattle-tools"
   ```
2. Copy [the sample](https://github.com/denbezrukov/rattle-tools/tree/52bad1c61dd116e5495747aa7d7cf3c29437163a/fixtures/m1/a) to a temporary folder. Open that
   copy as your only folder. Use a local desktop window and leave Auto Save
   off. Review the folder before granting trust. In Restricted Mode you get
   coloring only.
3. Install your local VSIX using **Extensions → Install from VSIX**. In the
   local profile's **User Settings**, set `rattleTools.serverPath` to the
   absolute path of the executable. For example, on Linux or macOS you
   could use the following user setting.

   ```json
   {
     "rattleTools.serverPath": "/home/me/trusted tools/rattle-tools"
   }
   ```

4. Open either file. Use **Go to Definition** on `larger` in the contract
   on line 26 of `src/lib.rt`. Expect the declaration on line 8 of
   `specs/Lib.antt`. Change `specs.larger x y }` to `specs.}`. With the
   caret just after the dot, use **Trigger Suggest** and accept `larger`.
   Undo. Revert the caller, remove both lines defining `larger` from the
   provider without saving, and check the two caller errors. Undo to clear.
5. Use **Rattle Tools: Restart Pair Server** after replacing the executable
   or to retry setup. A path change also restarts the server. A single
   process runs `lsp --pair` in the local folder, using the live text of
   eligible open documents. A closed file comes from disk.

The extension reads the machine's user setting only. It ignores project
settings, does no executable search and never downloads a binary. Use an
absolute physical path outside the project with no symbolic links in any
component and no other hard links to the executable. Spaces are fine.
The extension checks the path at each launch. Keep control of the file
and its parent directories so they cannot be replaced after the check.

This version expects `rattle-tools` 0.1.0, UTF-16
positions, full synchronization, definition and dot completion. If setup
fails, check the Rattle Tools language status and the Output panel.

## Build and test

Use Node.js 24 and npm 11. Stage the locked npm packages, a local VS Code
executable and the Rust dependencies before disconnecting. In the repository
root run the server build from step 1 above and
`cargo build --locked --offline -p rattle-tools --example delay_proxy`.
Then run the following commands from
`editors/vscode`. The two example paths assume the default Cargo target
directory. Choose the VS Code application executable for your platform.

```sh
export VSCODE_EXECUTABLE_PATH="/absolute/path/to/code"
export RATTLE_TEST_SERVER="$(cd ../../target/release && pwd)/rattle-tools"
export RATTLE_TEST_PROXY="$(cd ../../target/debug/examples && pwd)/delay_proxy"
export npm_config_offline=true
npm ci && npm test
```

The tests use a display, fresh development hosts, isolated profiles and
private copies of the sample. The test launcher stays outside the folder.
The positive controls disable the workspace trust prompt **only** on these
copies. The restricted profile keeps the trust system enabled.

- `oneClientForBothLanguages` checks both opening orders, full changes,
  language exclusions, positions, diagnostics and the Dot suggestion.
- `trustedExecutableOnly` checks the selected path, working directory,
  arguments and refusal to start in Restricted Mode. It also checks
  indirect paths and hard links using empty files without launching them.
- `changedProviderInvalidatesCompletion` holds a real completion until a
  provider edit reaches the server. It checks delivery of the old reply,
  rejection of the obsolete suggestion and replay of the dirty provider.

To run from source, use `npm run compile` and start your installed VS Code
executable with `--extensionDevelopmentPath="$PWD"` in an isolated profile.

Use an already installed `@vscode/vsce` 4.1.1 and run
`vsce package -o rattle-tools.vsix` here for a local development artifact.
The server, relay and test entry points are separate from the installed
extension. Keep the artifact private.

## Scope of the checks

These tests cover the pair workflow in the extension host. Use the
[editor procedure](https://github.com/denbezrukov/rattle-tools/blob/52bad1c61dd116e5495747aa7d7cf3c29437163a/docs/testing/m1-editors.md) for additional
interactive checks, including real workspace trust, unsaved restart,
discard, accepting an already visible suggestion and delayed replies.
A suggestion requires one caret after the dot or at the end of the
matching name. An old choice can stay visible when the provider changes.
Accepting that choice should leave the text untouched. A text-neutral undo
step can remain if you type before accepting. A fresh matching suggestion
can appear after a prefix edit. These checks cover open buffers on a
stable disk fixture. Linux development results leave macOS arm64 and
other untested desktops unverified.

## Grammars

The Rattle grammar is a local TextMate grammar. It includes AnTT within
common contract blocks. Coloring is approximate, particularly across
malformed and multiline clauses. The surface grammar is an unmodified
copy of [Anthropic's generated AnTT grammar](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/antt/editors/antt.tmLanguage.json).
Its generator is [words.py](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/antt/tools/words/words.py).
Run `python3 tools/words/words.py --check` from that upstream `antt`
directory when updating. See the grammar license in `LICENSE` (`LICENSE.txt` inside the VSIX) and
[upstream third-party notices](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/antt/NOTICE.md).
