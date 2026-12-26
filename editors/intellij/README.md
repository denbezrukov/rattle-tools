# Rattle Tools for IntelliJ IDEA

This development plugin connects one local Rattle project to one
`rattle-tools` process. Follow a contract reference from `src/lib.rt` to
`specs/Lib.antt`, complete a member after `specs.` or inspect a structural
error. The Rust server analyzes the two files. It does no proof checking.

This plugin targets unified IntelliJ IDEA 2026.1.4 (IU-261.26222.65)
with the native LSP module on a local Unix filesystem. The Gradle build,
installation, tests in IDEA and UI workflow are still unverified. The
Linux development checks use a separate JVM harness. See [what remains
open](#what-remains-open) before using a development archive.

## Prepare a disposable pair

Build the matching server from a reviewed checkout with the locked
dependencies already staged. From the repository root, offline, run

```sh
set -eu
umask 077
trial=$(cd "$(mktemp -d)" && pwd -P)
cargo build --release --locked --offline -p rattle-tools --bin rattle-tools
install -m 700 target/release/rattle-tools "$trial/rattle-tools"
cp -R fixtures/m1/a "$trial/pair"
"$trial/rattle-tools" check --pair --workspace "$trial/pair" --json
printf 'Project folder  %s/pair\nServer path     %s/rattle-tools\n' "$trial" "$trial"
```

Check for a clean result. Use a private, installed copy of the binary.
Cargo can leave hard links in its build tree. The setting requires a
literal absolute path to a regular executable with a single link outside
the project. Use the physical path printed above. Neither the file nor
its parent directories may be symlinks. In particular, a linked directory
can let a project redirect an otherwise external command. Use no arguments
or dot segments. Interior spaces are fine.
Avoid trailing spaces, a final slash, backslashes and control characters.
IDEA can change a program name containing these characters. Keep the
executable and its parent directories under your control. The plugin does
no PATH lookup, shell expansion or download. No project setting selects
a command.

## Build and start the sandbox

Use JDK 21, the Gradle 9.9.4 wrapper, Kotlin 2.3.20 and the IntelliJ
Platform Gradle Plugin 2.20.1. Stage the wrapper distribution, plugins,
IDE, bundled JetBrains Runtime, platform test framework, instrumentation
tools and dependencies before disconnecting. Use the same Gradle user
home throughout. For a local copy of the pinned IDE, pass
`-PideaHome=/absolute/path/to/idea` on every invocation, using the
installation directory (`Contents` inside the macOS app). Check the
product build, architecture and bundled LSP support first. This still
needs the other build and test dependencies.

In a clean checkout and a disconnected environment run

```sh
cd editors/intellij
./gradlew --offline clean test buildPlugin
./gradlew --offline runIde
```

Check `build/reports/tests/test/index.html` for both
`testSameDescriptorForBothFiles` and `testRustFileUnaffected`, and for
the tests in `PairPolicyTest`. Require zero failures and zero skips.
Use a fresh sandbox. To test the Gradle-built archive separately, choose
**Settings → Plugins → Install Plugin from Disk** in a disposable
profile and select the ZIP under `build/distributions/`. Never use the
sample as the Gradle project.

## Try the pair

1. Disable automatic saves on idle and on switching applications in
   **Settings → Appearance & Behavior → System Settings**. Disable any
   save actions. Open the printed `pair` directory as the sole local
   project root. Only grant trust after checking this copy.
2. Open either file. The plugin registers `.rt` as Rattle and `.antt`
   as AnTT. Check local coloring before selecting a server. A file such
   as `Lib.core.antt` can receive AnTT coloring through its suffix. Only
   the two exact paths above use the server. Ordinary `.rs` files keep
   their existing handler.
3. In **Settings → Tools → Rattle Tools**, enter the printed server
   path. Apply. This application setting stays on the machine and affects
   all open projects. Clearing it stops analysis. The native manager
   starts the selected executable in the project root with two literal
   arguments, `lsp` and `--pair`, and synchronizes full texts over stdio.
4. Use **Go to Declaration or Usages** on `larger` in the contract on
   line 26 of `src/lib.rt`. Check the signature on line 8 of
   `specs/Lib.antt`. Change `specs.larger x y }` to `specs.}`. Request
   **Basic Completion** just after the dot. Choose `larger` once and
   check that the closing brace remains. Restore the original caller.
5. Without saving, remove the last two lines defining `larger` in
   `specs/Lib.antt`. Check both caller errors on lines 16 and 26.
   Repeat the disk check in the shell. It should still be clean.
   Undo the provider edit and check both errors clear. Repeat the trial
   with the other file open first.

A setup warning can indicate a missing or unusable path, multiple roots
or an incompatible server. Use `rattle-tools` 0.1.0 with full sync,
UTF-16, definition and dot completion. If a previous process has not
exited, check its state before retrying. After replacing a binary use
the Language Services widget to restart, or clear the setting, apply,
then restore the trusted path.

## What remains open

The Linux harness exercised the Kotlin adapter, selected platform code,
LSP4J and the real Rust server. It supplied substitutes for unavailable
IDE services, including tab state, trust and process management. The
official platform build could not resolve the offline IDEA SDK. Package
structure and compiled API references alone cannot prove plugin loading.

Run the [editor checks](../../docs/testing/m1-editors.md) with the private
test proxy on a supported host. Check the first response after a restart
with a dirty provider, a closed provider on disk and two separate IDE
processes on the same path. Record each PID, both live texts and versions,
the actual selection and the visible errors. Test delayed results and
attempt to accept an already displayed completion after either document
changes. Check every edit including temporary prefix deletions. The
plugin checks individual lookup items and the current connection. IDEA
owns the popup, insertion and diagnostics display.

IDEA 261 prepares each full open by
[asking for the language ID](https://github.com/JetBrains/intellij-community/blob/456919a9624bae72ac12efafc35d2b916cb0c5c5/platform/lsp-impl/src/impl/DefaultLspDocumentAdapter.kt#L64-L75)
under a write lock. The adapter uses that point to record the current
document before any response arrives. It waits for the unversioned
close of any previous open and a current provider report before
accepting the paired caller diagnostics. Recheck that ordering on
other builds and after rapid close and reopen with a reused version.
Also edit an unsaved, hidden file after dropping the previous buffer.
IDEA can send a new open for that edit without reopening a tab.

Check the saved bytes before and after closing the last provider tab.
IDEA can keep an unsaved document after its tab closes and replay it on
restart. Count a discard only if the server saw the dirty text, received
`didClose` and recovered the original target without a save or undo.
Keep silent saves, missing close events and unobserved timing intervals
in the test record. The [full procedure](../../docs/superpowers/plans/2026-12-21-editor-delivery.md#task-17--intellij-idea)
also covers missing capabilities, project overrides and startup recovery.

## Wrapper provenance

The wrapper was generated with the [Gradle 9.9.4 binary distribution](https://services.gradle.org/distributions/gradle-9.9.4-bin.zip).
The [distribution checksum](https://services.gradle.org/distributions/gradle-9.9.4-bin.zip.sha256)
is pinned in `gradle/wrapper/gradle-wrapper.properties`. Verify the
[wrapper JAR](https://services.gradle.org/distributions/gradle-9.9.4-wrapper.jar.sha256)
before running it. The batch script has LF line endings in Git. Its
original CRLF SHA-256 was `f17917f8dbe61182b149273ee78090fec1197442c3f38276af907bfa5190db16`.

```text
621008afc4f5d59357fcf06ffa644dd5aade5e091bdc363742710445f73cdaf8  gradle/wrapper/gradle-wrapper.jar
a5a5c199ba02189ae8c46a334223371a20599d9c298ef65e7540ede4a3f72d59  gradlew
31ec098bd961c460b62875950c3eff5c8213bcb0bbde38d769b88512877fd21f  gradlew.bat
```
