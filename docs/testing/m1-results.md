# M1 editor results

**M1 remains open.** Use VS Code for the Linux sample. In Zed, refresh
the menu after either file changes. Accepting an old item can still
overwrite newer text. The IntelliJ adapter now checks which document
requested completion. Its native build and editor behavior remain unverified.

## Linux editor checks

We tested [the merge of PR #37](https://github.com/denbezrukov/rattle-tools/tree/4dfa92509e2afe0fc9cd79f158039f58f9dbb20c)
on 27 December 2026. The product, configuration, policy and fixture revision
was `4dfa92509e2afe0fc9cd79f158039f58f9dbb20c` and the Git tree was
`8152f543866f0ce310eb2c3114fffe0a7931fdad`. We used [pair A](../../fixtures/m1/a)
offline on Debian 13 x86-64, with Auto Save off in the desktop trials.
The installed VS Code extension, Zed and the JVM harness used the same Linux
`lsp --pair` executable. The [build records](#linux-builds-and-timings)
distinguish that server from the separate build in the offline kit.

| Client | OS and build | Adapter | Server | Grammar | Offline launch | Sessions | Navigation | Completion | Diagnostics | Recovery | Delayed edit | Restart | Failure behavior | Evidence |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| VS Code | Linux 1.151.1 | [`d777aa8`](https://github.com/denbezrukov/rattle-tools/commit/d777aa8502af1bd78f89c0e4480b4bfff5d80915) | `c59265c` | [TextMate](../../editors/vscode/syntaxes) | Installed VSIX | 114 recorded, 4 direct | Line 8, column 12 | 16 inserted and undone in matrix | Two errors, then clear | 3 observed discards | No stale edit seen | Dirty pair replayed | Setup warnings and recovery | [Trials](#installed-vs-code) |
| Zed | Linux 1.33.0 and 1.34.0 Preview | [`3f3f1c9`](https://github.com/denbezrukov/rattle-tools/commit/3f3f1c9c0f6e92cfa7fd9273190a7aa06767017a) | `c59265c` | [Tree-sitter](../../editors/zed/grammars) | Private sample | 56 recorded, 24 direct, 12 direct repeats, 104 in restart study | Both uses reached line 8 on repeat | Current item inserted | Two errors, then clear | 8 discards | Failed, stale insertions | Failed, false check mark | Startup warning observed, trust limit remains | [Trials](#zed-refresh-and-restart) |
| IntelliJ IDEA | Linux JDK 21, target 2026.1.4 | [`1c8457a`](https://github.com/denbezrukov/rattle-tools/commit/1c8457a0f175645b8a16f7674b978eafa2453f1d) | `c59265c` | [Kotlin lexer](../../editors/intellij/src/main/kotlin/FileTypes.kt) | IDE blocked | 1,335 harness, 0 IDE | Target returned | Caller only in harness | Sent to harness | Harness only | Harness only | Harness only | SDK unavailable | [Trials](#intellij-completion) |

### Installed VS Code

Use the [corrected VSIX](../../editors/vscode/README.md) in a fresh
profile. In two profiles without a relay, four jumps reached line 8,
column 12 of `Lib.antt`. In each file order we accepted `larger` and
undid the insertion. We removed the definition without saving. The server
process changed on restart. Both errors were present before and after
that change. Restoring the definition cleared them.

Six profiles with the [test relay](m1-editors.md#prepare-a-private-test-launcher)
ran 100 cases over 106 connections. These included 18 held suggestions,
six held diagnostic reports and six dirty restarts. No stale insertion
appeared in the recorded edits. In four additional connections we checked
both uses after moves and renames, the later jump after a syntax error,
a caller-only restart and six unsaved closes. Three closes followed
errors seen by the client. On three immediate closes, the server saw
only restored text.

In two fresh profiles, a missing executable triggered setup guidance.
When the relay removed completion support from the initialization reply,
the extension warned and stopped before sending either document.
Restoring the capability and restarting brought back navigation in both
file orders. These checks added four connections. All 114 recorded
sessions had a shutdown reply, a forwarded `exit` and server status 0.

The installed trials used the corrected VSIX with SHA-256
`6aec94f63d9c85b4372a7696e390fa1d7ca9738e1b1df4c21caa6f2f838e0905`.
We ran an observer in an Extension Development Host alongside the
installed extension. The [build checks](#linux-builds-and-timings)
also tested the adapter from source.

### Zed refresh and restart

Use the [private profile](../../editors/zed/README.md#open-the-sample)
only with its sample. A [trusted project](#zed-launch-settings) can
still select a command before the extension runs. We used Stable 403
and Preview 404, both file orders and 72 fresh profiles. The private
[extension](https://github.com/denbezrukov/rattle-tools/pull/37) used Wasm SHA-256
`81da116f774025fc1cd4f661ba3758c563df0278e2f9e801b42957eab877bb5d`
and [launcher source](../../editors/zed/scripts/launch.py) SHA-256
`4e02303a8142e3cfb18864e3d7329646d784e8011471bd446ece00b66272917c`.

**After an edit or restart, [refresh the menu](../../editors/zed/README.md#refresh-an-open-suggestion).**
New profiles use Ctrl+Space to dismiss an open list and request another
in a full `.rt` editor. This affects suggestions from any provider in
that view. The Rattle item shows `Esc then Ctrl+Space after edits or restart`.
This hint describes the manual sequence for an older keymap. It cannot
prevent an obsolete edit. Wait for the new name before accepting. If
the list stays closed, Enter can insert a newline. After a restart, wait
for both buffers to reopen and try again.

* **Direct server, 20 profiles.** Trigger suggestions after `specs.` on
  line 26. Replace both occurrences of `larger` with `greater` in
  `Lib.antt` on disk without moving focus. We tried overwriting
  and replacing the file. Enter inserted the old name in all eight
  trials without a refresh. After Ctrl+Space and a new match, Enter
  inserted `greater` in all eight.
  Four unchanged controls inserted `larger`.
* **Delayed replies, 20 profiles.** Hold the answer to `specs.` until
  the relay forwards `specs.other`. With automatic completion off,
  **Confirm Completion** replaced `other` with `larger` in three of four
  trials. In the fourth, a Stable provider-first screen showed no menu.
  That trial kept `other`. In a second series we waited for the old
  item to appear. All four confirmations then overwrote the new word.
  Refreshing first preserved `other` in all eight corresponding trials.
  Four automatic trials also kept `other`.
  These checks invoked the confirmation action. Enter has separate behavior.
* **Other delays, 12 profiles.** Four new `larg` requests returned
  `larger` and we left those lists unaccepted. In four provider deletions
  the caller lost focus. Fresh requests returned nothing. Four delayed
  diagnostic streams delivered the two errors followed by the clear.
  The interval between those reports is visually unverified.
* **Startup and recovery, 20 profiles.** Four direct F12 trials selected
  `larger` in `Lib.antt`. Both Preview screenshots show line 8. Both
  Stable screenshots still show the caller, so the exact line is
  unverified in those two trials.
  Four missing executables and four omitted
  completion capabilities produced guidance. Restoring each and
  restarting recovered the affected feature. Four healthy starts
  and eight healthy restarts showed no warning in the samples.
  Four more profiles exercised two discards each and a syntax error.
  The later reference still resolved and undo cleared the error.

All 56 recorded connections had shutdown replies. The relay forwarded
`exit` in 39 and those 39 ended cleanly. Of the rest, two recorded
status 1 and 15 have unknown status. Direct trials lack a protocol
trace. Zed logged an application quit timeout in all 72 profiles.
Two earlier Stable captures showed no menu in the initial screenshot.
We kept those separately and repeated both trials.

**Twelve additional direct F12 trials** covered both builds and file
orders. We copied the text from the start of each file to the cursor.
We jumped from the first byte of each use on lines 16 and 26 and from
inside the second use. Every jump selected `larger` at byte range
`[161, 167)` on line 8 of `Lib.antt`. The same word also appears on
line 9. All twelve profiles logged an application quit timeout.
Server exit status is unverified.

**Earlier PR #37 menu checks.** Before the merge, we renamed the member
to `largish` without saving. Direct confirmation inserted the obsolete
`larger` in four trials during a held initialization and four after both
files reopened. For the first four, we checked the caller text that
reached the replacement server. Intermediate edits are unverified.
After both files reopened, refreshing and waiting inserted `largish`
in all four retries.
These trials are separate from the integrated results.

**Restart display failed.** In a separate study, we removed the
provider definition without saving and waited for both errors. We
restarted the server and held its normal shutdown reply for 850–939 ms.
Both underlines disappeared and a check mark appeared before the
replacement started in **100 of 100 restarts**, 25 per build and file
order. Both errors returned.
Treat the check mark as inconclusive until the caller has a fresh report.
The delay isolates the sequence of events. It does not measure typical
restart latency.

All 104 connections in this study had shutdown replies. The relay
forwarded `exit` in 67 and those 67 ended cleanly. Of the rest, five
recorded status 1 and 32 have unknown status. All four profiles logged an
application quit timeout. We excluded one earlier 25-restart run because
a control window had too few samples. We repeated all four combinations
with longer observation windows.

### IntelliJ completion

Before the fix, all 12 AnTT requests in a focused JVM test
passed the completion check. The server returned no items. Handling the
request could still suppress ordinary word suggestions. [PR #36](https://github.com/denbezrukov/rattle-tools/pull/36)
declined all 12 provider requests and kept all 12 valid caller requests.

On the integrated product the harness ran 1,135 regression sessions,
including 100 rapid reopens, 200 trials with edits around close and
reopen, and two JVMs sharing the same disk files for 100 turns.
Two runs of the same 100 document checks distinguished two editors
viewing the live caller from the provider, an unrelated file and a
copy of the caller. All 1,335 sessions recorded a shutdown reply, a
forwarded `exit` and server status 0.
We used JDK 21, selected platform components, substitute IDE services and
the real Rust server. All 16 Kotlin policy tests passed. The JVM harness
JAR had SHA-256
`f070e6ffd4c06fe71a8a593e8f2f26dee749abe4af04aad5028a8353ac1aee66`.

The full Gradle tasks `test`, `buildPlugin` and `runIde` each exited 1.
The local cache lacked `idea:idea:2026.1.4`. No native fixture ran.
Use the [sandbox procedure](../../editors/intellij/README.md)
with unified IDEA 2026.1.4 and its LSP module. Check both file orders,
a split caller, the provider’s regular word suggestions and what the
menu actually inserts after a delayed response.

### Linux builds and timings

The clean checkout passed both locked offline Rust suites with 256
tests each. All 16 integration targets ran in each profile. Formatting,
Clippy, rustdoc and the Apple Silicon compile check passed. The core
crate had no normal dependencies. For Base,
Remove, Break, Unavailable, Both and Restore, the CLI reported pair scope
and exits **0, 1, 1, 2, 2, 0**. `Both` combines the damaged caller
with a missing provider. The byte checks covered the original files and test copies.

The factory built the release server with Rust 1.100.1. Its SHA-256
was `c59265c754cb25f22d75e5a117589af7e0ed8de941252462b57040e7d9f97520`.
A second build inside the extracted offline kit embedded different
dependency paths. Its SHA-256 was
`23ef09b079dd126a28b5e7488de691f53579bc3490475e9b925f08c8fbdc8daf`.
It matched all six CLI outputs. We configured the VS Code development
host suite with this build. All seven checks passed, including one in
a restricted workspace where the server had to stay stopped. We used
the same build for the measurements below.

On a shared Intel Xeon Platinum 8573C VM running Debian 13 and Linux
6.18.64, we ran six [measurement passes](m1-measurements.md) of 100
samples and 100 memory cycles each. Median cold definition time was
4.151 ms in the library and 8.486 ms over stdio. The median of the
six warm p95s for definition was 108.4 µs and 1,404.8 µs respectively.
For completion it was 114.3 µs and 1,330.0 µs. Peak sampled resident
memory was 1,692 KiB and 2,608 KiB. **29 of 30** paired p95 comparisons
varied by more than 10%. Treat these as noisy Linux measurements.

### Replay the Linux checks

Use [the editor procedure](m1-editors.md) for a new run. The maintainer
can replay the private captures using Python 3.11 or newer and Pillow.
Check each SHA-256 before extraction and follow the enclosed instructions.
The replays verify the recorded outcomes, including the failures.

* `rattle-tools-vscode-4dfa925.zip`
  `f7b8232af88c53b51903a6079619795e8b8c66077534126d3a4084b6bd0ad253`
* `rattle-tools-vscode-startup-4dfa925.zip`
  `f2a3f564f5df4e1d0831406064271dea45debb26fd59cbfbd9305d29eacd0066`
* `rattle-tools-zed-4dfa925.zip`
  `e755b52d92d66a964a358aa8cc51f4c66bb2b86da3fba94a75b6627589e68aac`
* `rattle-tools-zed-navigation-4dfa925.zip`
  `cd9fd28a6cf49e4a2a7287c241d95d37821b89e5d36616f182d277304eacfce5`
* `rattle-tools-zed-shutdown-4dfa925.zip`
  `0ff9a54451e4f285c59d09a87f80310c16b2153136480eca38d0e48818f97623`
* `rattle-tools-idea-4dfa925-evidence.zip`
  `edb63db2683cd6c4fcbd9a84d7c0e684d42d6a6de05f9b7fa5b7b98b42553556`
* `rattle-tools-linux-4dfa925.zip`
  `90acfeb0d25709e92f3399b2d9db551487675a4e0dc56a10e820b32a9c227a28`

The two pre-merge archives below cover the IntelliJ comparison in
PR #36 and the earlier Zed menu checks in PR #37. Their sessions are
excluded from the table.

* `rattle-tools-idea-1c8457a-evidence.zip`
  `2350bb87fb20480f12550841b89c20131edbd1338acee441cdc83bd84555bd6b`
* `rattle-tools-zed-refresh-3f3f1c9.zip`
  `0742dc57890a296c0c0ac4db23ec4efac1e77d09ad3caf19f5ac0459ee038ed0`

**Before sign-off**, repeat the shared offline procedure in all three
native editors on macOS arm64, record the [timing baseline](m1-measurements.md)
on one fixed machine and resolve the outstanding Zed failures. Do not
count the compile check as a Mac run. M1 still needs maintainer sign-off.

The older sections below retain their original revisions and results.

## Zed startup warning

On 27 December 2026, we tested the merge of [PR #34](https://github.com/denbezrukov/rattle-tools/pull/34)
at [`2f92d3de143bd1ce4581b1e1bffd3c5211cb3d89`](https://github.com/denbezrukov/rattle-tools/tree/2f92d3de143bd1ce4581b1e1bffd3c5211cb3d89).
The Git tree was `e897ec794602be1a0a6c6aee4ade50455972e59f`.
Use the [private profile](../../editors/zed/README.md#open-the-sample)
only with its inspected sample. The launcher checks the reply on Zed’s
own connection. If a feature is missing, [restore the matching server](../../editors/zed/README.md#check-a-startup-warning)
and run **Restart Language Server**. After editing either file,
[dismiss old suggestions](#when-zed-keeps-an-old-suggestion) with
Escape and request a new list with Ctrl+Space.

The Linux startup trials used 44 fresh profiles across both opening
orders on Stable 1.33.0 (403) and Preview 1.34.0 (404).

| Trial | Observed result |
| --- | --- |
| 4 replies with completion removed by the test relay | 4 visible warnings. Coloring and definitions still worked. Restoring the feature and restarting brought back completion. |
| 4 ordinary starts and 8 healthy restarts | No warning on the sampled screens. Both errors returned after all 4 restarts with a dirty provider. |
| 4 missing executables | **Show error** named the server and setup script. Restoring the file and restarting recovered navigation. |
| 4 direct launches without the relay | F12 selected `larger` in `Lib.antt` in all four. Three screens show line 8. The Stable caller-first screen still shows `lib.rt`, so the target line in that run is **unverified**. |
| 28 settings checks with both executable paths absent | 16 conflicts refused. 12 attempts used the expected arguments. No command ran. |

All 8 dot-triggered insertions and undos matched the expected text.
All 20 recorded connections replied to `shutdown`. In 12, the relay
forwarded `exit` and confirmed a successful server wait. The other
8 exit statuses are unknown. Separately, Zed logged an application
quit timeout in all 16 live profiles.

### Linux recheck for PR #34

**Zed restarts.** With the definition removed but unsaved, we ran
50 restarts per opening order in each build. We delayed the second
open by at least 650 ms in 40 of the 200 restarts. The server sent
no caller reports before both opens. All 200 early shortcuts needed
a retry. The first request in each case found no target and both
errors returned. With only the caller open, both builds found the
saved definition. The [ordering limits](#zed-restart-fix) still apply.

All 200 paired restarts recorded a shutdown reply. We saw a forwarded
`exit` and a successful server wait in 76 Stable and 64 Preview cases.
Five servers exited with status 1. The other 55 statuses are unknown.

In 100 separate restarts without a relay, 50 per build, every run
showed a check mark while both error underlines were missing. Both
underlines returned every time. We saw no such gap in 20 intervals
without a restart. These screen samples cannot measure the exact
duration or rule out changes between samples.

**Zed edits.** We saw six failures in 14 recorded trials on Stable.
With automatic completion off, two delayed suggestions replaced a
newly typed prefix. Four more insertions used an obsolete name after
a background edit in the other buffer. We dismissed one ambiguous
match without testing acceptance.

In 20 separate trials without the relay on Stable and Preview, we
changed the specification on disk in 16 disposable copies while a menu
was open. Accepting the old item inserted `larger` in all eight attempts.
After Escape and a fresh request, all eight retries inserted `greater`.
All four controls with the original file inserted `larger`. Both builds
warned about a missing file in two further trials. Restoring it brought
back navigation.

In four move and rename trials, we saw 44 exact selections, eight
expected misses and four insertions of `greater`. In two Stable windows
sharing the same disk files, all 100 jumps and 100 expected misses
matched the unsaved state in the right window. Only one of the two
relays recorded a complete stop.

**VS Code 1.151.1.** Across 100 cases we saw 16 insertions with undo
and 18 delayed suggestions. In a separate check, all 100 discards
allowed a jump. The server saw the unsaved change in 51 cases. In the
other 49 it saw only the restored text. Two windows made 200 correct
decisions on the same pair. We saw an early clear on the wire in
four of 100 delayed restarts. The adapter retained both errors in the
observed diagnostic events.

Two extra runs stopped because the test checked for the recorder’s
exit as soon as it logged a successful server wait. We kept both
failures. A separate check that waited for both processes passed.
In 100 more starts with completion withheld, no document opened
on the connection. Restoring completion brought back navigation.

**IntelliJ IDEA 2026.1.4.** The Kotlin adapter ran in 1,135 JVM
harness sessions with the Rust server. The harness detected seven
deliberate faults. All 15 policy tests passed. The native Gradle
tasks `test`, `buildPlugin` and `runIde` stopped at the missing SDK.
We ran no native IDEA session.

**Engine.** All 256 tests passed in both debug and release.
The six CLI cases matched twice. The macOS arm64 target passed
`cargo check`. Six Linux trials collected 6,000 warm measurements.
For the same binary, 25 of 30 paired p95 comparisons differed by more than 10%.
These timings cannot establish the native Mac baseline.

### Private evidence for PR #34

Rebuilding reproduced the reviewed server and all 23 Zed package files.
The new VSIX matched the 242 names, contents and file attributes in
the corrected package (`6aec94f…`) and three later builds. All
timestamps changed. The entry order matched the preceding build
(`3c2d6ae…`) and differed from the other three.
Check the SHA-256 values before extraction. Keep the recordings private.

```text
c59265c754cb25f22d75e5a117589af7e0ed8de941252462b57040e7d9f97520  rattle-tools
4e02303a8142e3cfb18864e3d7329646d784e8011471bd446ece00b66272917c  launch.py
47187613dee56569a4e9747ecd6c60879488b171e5ffe1a1d259971dcfef6fd6  extension.wasm
addc6f8dca0da670915fc502ec1dccbb1c3858f0c78c4f2374f82694ee5fd646  rattle-tools-zed-35c60a3.zip
98b8f196b648c99007790a0e0038078733936c87cc0c39c2c531be8b81d60e66  rebuilt VSIX
2f92a4fa25f447c6161ccd897e84e107a8ecb9fc41f9e58f8f8480486228d838  rattle-tools-zed-restarts-2f92d3d.zip
27033a278bc9601bfa795e49781963b55155c79f58f59513d7edf5094e476c29  rattle-tools-integration-2f92d3d.zip
```

With Python 3.11 or newer, run `python3 -I -B verify.py --controls`
inside the integration archive. See `zed/startup` for the warnings.
Across all 47 recorded Zed connections in `connections.json`, including
the 20 startup connections above, we saw 47 shutdown replies and
31 complete stops. Four servers exited with status 1. The other
12 exit statuses are unknown.

Run `python3 -I -B verify.py stable` and `python3 -I -B verify.py preview`
inside the restart archive. The Stable caller-only control appears
in both archives. Count it once.

The sections below describe earlier revisions. Reports of silent
startup without completion apply to builds before PR #34.

## Zed launch settings

The 27 December 2026 trial used the merge of [PR #30](https://github.com/denbezrukov/rattle-tools/pull/30)
at [`398ef662f8a8a47719a168c2eec9f6ee599ce83f`](https://github.com/denbezrukov/rattle-tools/tree/398ef662f8a8a47719a168c2eec9f6ee599ce83f).
Use only the [private profile](../../editors/zed/README.md#use-only-the-private-profile)
with its inspected sample. Leave `lsp.rattle-tools.binary` unset.

When Zed asks for a command, the extension now refuses an explicit path,
arguments other than `lsp --pair`, extra environment variables and
unreadable settings. It sees only the settings at that instant. A trusted
project can select an executable and bypass this check entirely.

We tested seven settings in both opening orders on Stable 1.33.0 (403)
and Preview 1.34.0 (404). The extension refused all 16 conflicting
settings and kept the expected command in the other 12 cases. With the
earlier extension, Stable attempted all five conflicting launches we
tested. These 28 new and eight earlier trials used disposable user
settings with the executable absent. No command ran. Separately, both
channels recovered navigation after we removed a conflict and restored
the approved executable.

### Unsaved edits and restarts

- **Move and rename.** On each channel we opened the pair in both orders,
  moved the declaration down one line and shifted the second call. Both
  calls found the new line. Renaming only the declaration to `greater`
  produced two errors and no target. After updating the caller we could
  jump to `greater`. With the first call back on `larger` and the second
  reduced to `specs.`, a fresh suggestion inserted `greater` at the second
  call. The first call still had a missing-member error. Undo restored
  both texts. The four runs recorded 44 exact selections, eight
  expected misses and four insertions. All sent `shutdown`. None recorded
  a complete relay stop.
- **Restart.** We removed `larger` from the provider without saving.
  Each channel repeated 50 paired restarts per opening order.
  Ten per order delayed the second open at least 650 ms. The server sent no
  caller reports before both opens. All 200 trials returned both errors
  and no target. All 200 early shortcuts needed a retry. With just the
  caller open, each build found the saved definition on line 8. Of 100
  paired restarts per channel, 38 on Stable and 30 on Preview recorded a
  forwarded `exit` and a successful server wait. The [ordering limits](#zed-restart-fix)
  still apply.
- **Completion.** In 14 Stable trials, Zed inserted four obsolete
  suggestions after background edits. With automatic completion off, two
  delayed suggestions replaced a newer prefix. One matching suggestion
  was dismissed, so its safety is unknown. Press Escape and request
  fresh suggestions after changing either file. On both builds the
  [Server Info check](#remaining-zed-failures) exposed a missing
  `completionProvider` without an automatic warning.

### When Zed keeps an old suggestion

Zed can underline a missing name while still offering it at another call.
To reproduce this on Stable 403 or Preview 404, use the private profile
above with a fresh disposable pair, automatic suggestions on and Auto
Save off. Open both files and keep the specification clean.

1. In `src/lib.rt` on line 26, select from the dot in `specs.larger x y }`
   up to but excluding `}`. Type a period. Leave the menu open at `specs.}`.
2. Without moving focus, have another process change both occurrences of
   `larger` to `greater` in the copy of `specs/Lib.antt` on disk. Wait
   for the underline on line 16. The menu still offers `larger`.
3. Press Enter. Zed inserts `larger` and underlines it on line 26 too.
4. Repeat in a fresh copy. At step 3 press Escape, then Ctrl+Space.
   Check the name before confirming. Zed inserted `greater` and only
   line 16 remained underlined. Discard both test copies.

These 20 direct launches used the PR #30 build without a relay. We opened
the files in both orders on both channels and tested writing in place
and replacing the file. Zed inserted the old name in all eight trials
without a retry and the new name in all eight retries. Four unchanged
controls inserted `larger`. Retrying cannot guarantee freshness.
After the rename and before we pressed Enter, the CLI flagged both
uses of `larger` in the saved caller.

In two other direct launches a missing specification triggered a warning.
After we restored and opened the file, both jumps worked without a
server restart. The Server Info checks still showed no automatic
warning for missing completion support.

In 28 separate sessions a test relay held the first completion reply.
We used Zed’s Confirm Completion action. A controlled unsaved rename to
`largish` distinguished old and new replies after we typed `larg`.
Zed inserted `largish` in all 12 automatic trials without a retry and in
eight explicit retries. With automatic suggestions off, all four trials
without a retry inserted the obsolete `larger`. Four unchanged controls
passed.

Separately, 14 Preview trials repeated the Stable cases above with four
obsolete background insertions, two prefix replacements and one dismissed
match. All 42 relay sessions recorded shutdown replies. Nine of the 28
rename and control sessions and one of the 14 Preview repetitions
recorded a complete stop.

For these 64 additional Linux sessions, verify the private ZIP's SHA-256
before extraction. Run `python3 -I -B verify.py` inside the extracted
directory with Python 3.11 or later. A passing replay preserves the failures.

```text
3d6cefe70ddd67fe0cb51f472edfca87767f15bb4494808c3de314f4a4dfbb50  rattle-tools-zed-completion-398ef66-v2.zip
```

### When errors disappear during a Zed restart

In the private sample, delete lines 8 and 9 of `specs/Lib.antt` without
saving. Switch to `src/lib.rt` and wait for both errors. Run **Restart
Language Server**. Zed can briefly show a check mark even though both
calls are still wrong. Wait for the underlines on lines 16 and 26 to
return. Navigation should still fail. Undo the deletion in the
specification to restore the jump.

We sampled the Linux display in a new set of private trials on Stable 403
and Preview 404 with the PR #30 product. These are separate from the
200 restarts above. Each connection type used four windows, one per
build and file opening order, with 25 restarts per window.

- **Direct.** We saw a check mark during all 100 restarts and both
  underlines disappear during 98. In 87 we saw both changes in the same
  screen read. In 11 we saw them at different times. In two we caught
  only the check mark. All 20 control intervals without a restart kept
  both errors visible.
- **With a test relay.** All 100 restarts showed both changes together
  before the test harness sent the new caller report to Zed. The old
  server's last caller report and the new server's first both contained
  the two errors. The test held 80 initialization replies and also delayed
  the second open in 40 of those restarts. All 100 replacement servers
  replied to shutdown. The relay recorded 37 complete stops, three exit
  statuses of 1 and 60 without an exit status.

Both errors returned after every restart. Sampling can miss short changes.
Zed [removes diagnostics](https://github.com/zed-industries/zed/blob/3b41dc26161f439597e42a189131869c46775d8c/crates/project/src/lsp_store.rs#L13414-L13473)
when it stops a server. The [Preview code](https://github.com/zed-industries/zed/blob/2e0f5ba9d5d3fadcd7470c37b5d102c14088e656/crates/project/src/lsp_store.rs#L13414-L13473)
does the same. The [server fix](#zed-restart-fix) leaves the display issue
open. Zed still fails the restart check.

Verify this private archive before extraction. Run
`python3 -I -B verify.py --controls` inside it with Python 3.11 or later.

```text
0152f63d247c401cf50ca8a9e6c3776d40fddf61fd3d8c29245a74594b2e03cc  rattle-tools-zed-display-398ef66.zip
```

### Integrated Linux checks

| Client | Recorded scope | Results |
| --- | --- | --- |
| VS Code 1.151.1 | 231 captured connections, 4 direct launches | Across 100 cases we saw 16 insertions with undo and no stale insertion. In 100 restarts, five early clears reached the adapter. None appeared in the observed diagnostic events. |
| Zed Stable | 23 captured connections, 1 direct launch | Selected `larger`. Four discards restored navigation. Two windows returned 100 exact targets and 100 expected misses. |
| IntelliJ IDEA 2026.1.4 | 1,135 JVM harness sessions, 0 IDE sessions | The harness caught seven deliberate faults. Gradle could not run `test`, `buildPlugin` or `runIde` without the SDK. |

Of the 23 Stable captures, four recorded a complete stop, three an
incomplete stop and 16 no stop record. All 23 sent `shutdown`. Seven
sent `exit` and the relay forwarded it five times.
The four move and rename sessions, four Server Info checks, 16 startup
sessions and 200 paired restarts are separate. The Stable caller-only
control appears in both the integration and restart archives. Count it once.

The workspace passed 256 tests in each of debug and release, formatting,
Clippy, rustdoc and an Apple arm64 compilation check. No Mac binary ran.
All [six CLI cases](#workspace-and-cli) matched twice. The core had no
normal dependencies. In six serial runs, 6,000 warm measurements gave
these median p95s in microseconds. The same build varied by over 10% in
25 of 30 comparisons on this [shared Linux host](#timing-on-linux).

| Engine | Definition | Completion | Break | Remove | Undo |
| --- | ---: | ---: | ---: | ---: | ---: |
| library | 106.4 | 120.1 | 99.7 | 117.9 | 122.2 |
| stdio | 703.2 | 703.2 | 693.2 | 583.5 | 642.3 |

### PR #30 build and private evidence

The Git tree was `e411dab5dc2c142fe41a698e277e649d57fbd0c5`.
Rebuilding from the merge reproduced the reviewed server and all three
Zed Wasm files from [the reviewed head](https://github.com/denbezrukov/rattle-tools/commit/95d3b7e32c3c02aee3742272d99f304e34ad6696).
All 242 names, uncompressed contents and file attributes matched the
[corrected VSIX](https://github.com/denbezrukov/rattle-tools/pull/24). The rebuilt ZIP has
a different digest. Its timestamps and entry order changed. Verify each
SHA-256 before extraction.

```text
c59265c754cb25f22d75e5a117589af7e0ed8de941252462b57040e7d9f97520  rattle-tools
47187613dee56569a4e9747ecd6c60879488b171e5ffe1a1d259971dcfef6fd6  extension.wasm
3c2d6aee192e5ebe1ec5f9edb96e6c0643e41e9760d14301cbb80461ff8518e0  rebuilt VSIX
61cd9367486e3bc4405e8ccf3c87909a0e646563a613412ee7023d70468f124f  rattle-tools-zed-95d3b7e.zip
8fa312430403aa5919bff44a3d08014049cd50af9d672383edab827feb9cc751  rattle-tools-zed-startup-95d3b7e.zip
fcec56e20e0de11b48778493dd57293527b52933859483b7aafb209fcd04c1c8  rattle-tools-zed-restarts-95d3b7e.zip
a45ede88d8d2cdbda02e5b50a047469fcb0234ae97306c4eb41e96ac7c10802e  rattle-tools-integration-398ef66.zip
```

With Python 3.11 or newer, run these checks inside the corresponding
extracted folders. They verify the records, including the failures.

| Archive | Commands |
| --- | --- |
| Zed startup | `python3 -I -B verify.py` and `python3 -I -B controls.py .` |
| Zed restarts | `python3 -I -B verify.py stable` and `python3 -I -B verify.py preview` |
| Integration | `python3 -I -B verify.py --controls` |

## Zed restart fix

The Linux trial for PR #28 used [`f35c2849cb9134de5bca4737ae738a3b49996477`](https://github.com/denbezrukov/rattle-tools/tree/f35c2849cb9134de5bca4737ae738a3b49996477)
from [PR #28](https://github.com/denbezrukov/rattle-tools/pull/28).
When the caller opened first, the server could briefly report a clean
caller while Zed was restoring unsaved changes to the specification.
The [original trial](#zed) recorded 15 false clears in 100 restarts.

Each channel reopened both files 50 times in each order. The unsaved
specification lacked `larger`. Ten restarts per order held the second
open for at least 650 ms. All 200 trials produced both missing-member
errors and no definition. With only the caller open, each build found
the saved target on line 8 before the specification opened.

| Stock Linux x86-64 build | Paired restarts | Caller reports before both opens | Complete relay stops in paired restarts |
| --- | ---: | ---: | ---: |
| [Zed 1.33.0 Stable 403](https://github.com/zed-industries/zed/tree/3b41dc26161f439597e42a189131869c46775d8c) | 100 | 0 | 37 |
| [Zed 1.34.0 Preview 404](https://github.com/zed-industries/zed/tree/2e0f5ba9d5d3fadcd7470c37b5d102c14088e656) | 100 | 0 | 40 |

Every navigation attempt during startup needed a retry. The first
definition request reached the server after both opens. These traces
cannot tell us whether the editor briefly cleared its own display.
All paired trials sent `shutdown`. A complete stop also required
`exit` and a successful server wait.

The [server](../../crates/cli/src/lsp/sync.rs) waits for both files
or a matching `workspace/workspaceFolders` response after the first open.
The two tested Zed builds queue the existing buffers before that reply.
LSP makes no general ordering guarantee. Sending the reply ahead of a
later second open in a separate protocol test reproduced a false clear.
Retest the order on new editor builds.

### Remaining Zed failures

- **Stale edits.** Repeating the [14 completion and delayed-edit trials](#zed)
  produced four obsolete background insertions and two replacements of a newer prefix.
  Press Escape and request again after either file changes.
- **Launch settings.** Use only the [private profile](../../editors/zed/README.md)
  and its inspected pair. A trusted project can override the command.
- **Missing completion support.** In both channels, open
  **dev: Open Language Server Logs**, select **rattle-tools**, then
  switch **Server Logs** to **Server Info**. Check for version `0.1.0`,
  `definitionProvider` and a dot in `completionProvider.triggerCharacters`.
  Removing completion support from the startup reply removed that field
  from the panel. Navigation worked in all four checks. Restore the
  matching server and restart it. Keep Server Info private because it
  can contain environment variables.

### Linux recheck

The server rebuilt from the merge matched the reviewed executable byte
for byte. The adapters, grammars, fixtures, lockfile and policy match
the [earlier builds](#builds). The rebuilt VSIX has a different hash.
All 242 names, contents and ZIP file attributes matched both earlier
packages. The timestamps and entry order changed.

The [original editor matrix](#editor-matrix) identifies each adapter.
The table counts captured connections separately from direct launches.

| Client | Sessions | Navigation and diagnostics | Completion and delayed edits | Recovery and restart |
| --- | --- | --- | --- | --- |
| VS Code 1.151.1 | 231 captured, 4 direct | Line 8, column 12. Both errors, then clear. | 16 inserted and undone. No stale insertion observed in 100 cases. | 50 observed discards. Seven early clears on the wire, none in the observed diagnostic events over 100 restarts. |
| Zed 1.33.0 | 23 captured, 1 direct | Selected `larger`. Two windows gave 200 correct decisions. | Current insertion worked. Six stale edits. | Four discards restored navigation. The two connections from the caller-only control also appear in the restart archive. |
| IntelliJ IDEA, JVM 21 | 1,135 harness, 0 IDE | Harness returned the target and both errors. | Harness only | Seven deliberate faults caught. Native Gradle tasks still lack the 2026.1.4 SDK. |

The Zed count excludes the paired restart runs and four Server Info checks
above. Of the 23 captures, two had a complete stop, five recorded an
incomplete stop and 16 ended without a stop record. The Preview checks covered restart order,
Server Info and navigation.

The offline build passed formatting, Clippy, rustdoc, 256 tests in
each of debug and release, and the Apple arm64 compilation check.
The [six CLI cases](#workspace-and-cli) matched the original results
twice. The core had no normal dependencies. No Apple binary ran.

On the same [Linux host](#timing-on-linux), six serial runs produced
6,000 correct warm observations. Each value is the median of six p95s
in microseconds. Across three pairs of identical builds, 24 of 30
comparisons differed by over 10%. These figures describe a small
workload on a shared host.

| Engine | Definition | Completion | Break | Remove | Undo |
| --- | ---: | ---: | ---: | ---: | ---: |
| library | 112.6 | 85.8 | 106.0 | 109.1 | 101.3 |
| stdio | 622.9 | 559.2 | 602.7 | 529.3 | 525.7 |

### PR #28 build and private evidence

The Git tree was `8b401597d3e0e2d85ce63f93070477705997185a`.
The release server, rebuilt VSIX and private archives have these SHA-256
digests. Verify each archive before extracting it.

```text
c59265c754cb25f22d75e5a117589af7e0ed8de941252462b57040e7d9f97520  rattle-tools
fd876d0ded0a001f44ec4ce12740534fc68896701909170a593d40a45e1ac755  rebuilt VSIX
508ac8c29ad4cf66ef0c483c5132bd4bb989606de7b8fa3d572459cb01ba1350  rattle-tools-zed-restarts-cc971c8.zip
d6459dd1c6bebddbbcb4b666ccbe834c46f66670954e192d504fb69f7365964c  rattle-tools-integration-f35c284.zip
```

With Python 3.11 or newer, run `python3 -I -B verify.py stable` and
`python3 -I -B verify.py preview` inside the restart archive. In the
integration archive run `python3 -I -B verify.py --controls`. It includes
the current workspace and CLI results, the editor traces, the four
redacted inspection records and the raw timing samples. The checks
preserve observed failures. A missing result still blocks sign-off.

## Editor matrix

**Original Linux trial.** The matrix and all sections below describe
[`0d659969ecd97a412409d44a86f5aa88fe94c508`](https://github.com/denbezrukov/rattle-tools/tree/0d659969ecd97a412409d44a86f5aa88fe94c508)
after the [VS Code correction](https://github.com/denbezrukov/rattle-tools/pull/24).
Use the corrected VSIX in a fresh profile with an empty extensions
directory. Discard the earlier development VSIX at `d7eb458`.
Both versions display `0.1.0`.

The original Linux trials used the same two [source files](../../fixtures/m1/a) and
the same release executable. The binary column links to its SHA-256.
“Captured” counts recorded protocol connections, including restarts.
Direct launches had no protocol recorder. The [private replay](#private-replay)
contains the raw records. The evidence links distinguish
what the user saw from messages sent by the server.

| Client | OS and build | Adapter | Binary | Grammar source | Offline launch | Sessions | Navigation | Completion | Diagnostics | Recovery | Delayed edit | Restart | Failure behavior | Evidence |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| VS Code | Linux x86-64 1.151.1 | [`d777aa8`](https://github.com/denbezrukov/rattle-tools/commit/d777aa8502af1bd78f89c0e4480b4bfff5d80915) | [8795399](#builds) | [TextMate](../../editors/vscode/syntaxes) | Observed | 231 captured, 4 direct | Line 8, column 12 | 16 inserted and undone | Two errors, then clear | 50 observed discards | No stale edit seen | 1 filtered clear | Guidance and retry | [Trials](#vs-code) |
| Zed | Linux x86-64 1.33.0 | [`6e0b6e1`](https://github.com/denbezrukov/rattle-tools/commit/6e0b6e19057ac548c115af23eab60330c7de14c8) | [8795399](#builds) | [Tree-sitter](../../editors/zed/grammars) | Private pair only | 125 captured, 1 direct | Line 8, six bytes | Current item inserted | Two errors, then clear | 4 discards | Failed, 6 stale edits | Failed, 15 early clears | Failed, silent omission and override | [Trials](#zed) |
| IntelliJ IDEA | Linux JVM 21, target IU-261.26222.65 | [`ce0afc4`](https://github.com/denbezrukov/rattle-tools/commit/ce0afc4502a2c1a64b050ccc5723931205f56aa9) | [8795399](#builds) | [Kotlin lexer](../../editors/intellij/src/main/kotlin/FileTypes.kt) | Blocked in IDE | 1,135 harness, 0 IDE | Target returned | Item returned | Sent to harness | Harness only | Harness only | Harness only | SDK missing | [Trials](#intellij-idea) |

| Required host | VS Code | Zed | IntelliJ IDEA | Timing baseline |
| --- | --- | --- | --- | --- |
| macOS arm64 | Untested | Untested | Untested | Untested |

Use [the shared procedure](m1-editors.md) on the required host, offline,
without the Rattle compiler, Bazel or AnTT installed. The workspace passed
`cargo check` for `aarch64-apple-darwin`. No Apple binary ran here.

## VS Code

Two [installed extension](../../editors/vscode/README.md) trials started
the real executable in opposite file orders. Each had one process at a
time, used the pair as its working directory and changed PID on restart.
The command had exactly two arguments, `lsp --pair`. The caret landed at
the start of the declaration. Removing the unsaved export marked both
uses in the unchanged caller. Undo cleared them. Closing without saving
restored the disk target in 50 trials where the server had seen Remove.
In 50 immediate discards the dirty change was coalesced.

- Six profiles covered 100 editing cases in 106 connections and 4,584
  relay events. With both insert modes and both trigger settings, the
  tests included 16 current insertions with undo, 18 held suggestions,
  12 attempts before Remove reached the server and 12 after. The tests
  also tried further typing and unrelated suggestions alone and in a mixed
  list. No recorded obsolete acceptance changed the caller, even briefly.
  In six delayed diagnostic trials the relay delivered the held errors
  and then the clear after undo. The obsolete pair never appeared in
  the captured editor diagnostic events.
- In 100 delayed restarts one early empty caller report reached the
  extension. The [adapter](../../editors/vscode/src/extension.ts) waits
  for the provider report. Both errors remained in the observed diagnostic
  events. The first definition request followed both opens in every trial.
  With the provider closed, the first answer came from disk.
- Two windows on one path gave 200 matching answers over 100 turns with
  opposite unsaved provider states. Missing and incompatible servers
  produced guidance. Restoring the setup restored navigation. Restricted
  Mode kept coloring and started no server.
- The replacement matched all 2,300 installation decisions on inert
  files. Use a user-controlled physical path outside the project with
  no symbolic links or extra hard links. Keep its parent directories
  under your control. These checks cover path selection at launch.
  The VS Code runs used the installed VSIX and an observer extension
  in fresh Extension Development Hosts.

## Zed

Use the [private trial](../../editors/zed/README.md) with its own profile
and inspected copy of the pair. In the direct run the selected text was
exactly `larger`. Both languages shared one server. The two contract
interiors were [358,427) and [722,751) in UTF-8 bytes. Two windows on the
same path returned 100 correct targets and 100 correct refusals.
Four discards sent the dirty text and a provider close, then the next
query recovered the original target. The caller-only restart also resolved
the disk target before the provider opened. The delayed diagnostic
trial delivered the two errors and then the clear in order. Any transient
on-screen display between the two messages is unverified.

Three failures block qualification.

1. **Obsolete edits.** Leave the caller on `specs.` with a current suggestion.
   Keep the caller focused and apply Remove in the background through the
   test relay. Accept immediately, while forwarding is held, after the
   provider report, or with the original reply held across Remove. All
   four trials inserted `larger`. A fresh request then returned no items.
   With automatic completion off, holding the reply and typing `other`
   or `larg` also allowed the old item to replace the new text. The
   matching automatic prefix was left unaccepted because attribution
   was uncertain. Dismiss old menus and request again after either file changes.
2. **Restart order.** Restart with the provider dirty and request navigation
   during initialization. In 15 of 100 trials the wire carried an incorrect
   caller clear before the two errors. Caller-first produced 5 of 40 ordinary
   and 10 of 10 delayed cases. Provider-first produced 0 of 50. All early
   actions required a retry. The first actual replies had no target and all
   final error pairs were correct. A transient UI clear remains unverified.
3. **Setup.** Omit the completion capability. The editor sent no completion
   request and showed no useful explanation. A missing executable did show
   an error and retry worked. The [earlier host trial](https://github.com/denbezrukov/rattle-tools/pull/21)
   also found a trusted project could override launch settings. It used
   inert paths. This limit carries over from the same host and adapter.
   Keep the trial out of normal projects.

Only 37 of 125 relay connections recorded a complete stop. There were
73 incomplete stops and 15 absent stop records. In the separate direct
run, Zed returned zero and no server remained. We did not record the
server's exit status in that run. The [stock extension API](https://github.com/zed-industries/zed/blob/3b41dc26161f439597e42a189131869c46775d8c/crates/extension_api/wit/since_v0.6.0/extension.wit)
provides no veto at insertion time. Repeat these failures on a stock
build before changing their status.

### Retrying a completion

In the private sample, press **Escape** after either file changes. Wait
for current diagnostics, then use **Show Completions** (Ctrl+Space on
Linux). Check the new list before accepting. The callers matched the
expected text in all 100 retries. Zed can still accept an obsolete item.

These follow-up runs on the same Linux build are separate from the
matrix. Each of 100 trials made two requests, with 50 trials per opening
order. We used Ctrl+Space for 86 retries and a custom binding for 14.
When the list was empty, we invoked Confirm Completion directly to
avoid inserting a newline with Enter.

| Before the retry | Trials | Fresh answer | Caller after confirmation |
| --- | ---: | --- | --- |
| Unchanged at the dot | 14 | `larger` | `specs.larger` |
| Provider definition removed | 58 | Empty | `specs.` |
| Typed `other` during delay | 14 | Empty | `specs.other` |
| Typed `larg` during delay | 14 | `larger` | `specs.larger` |

A test relay applied Remove in the background. In all 58 cases the
relay saw the updated provider report and the remaining caller error
on line 16 before the retry. The typing trials used manual completion.
The recorded changes and copied text showed 28 insertions and 72
unchanged callers. Identical labels leave the selected row uncertain.
The records cannot exclude every transient edit.

A separate control ran without Rattle Tools. We used stock Zed, one
line of Rust and a Python test server. A delayed manual suggestion
replaced `api.other` with `api.larger` in all seven attempts, four with
Enter. The server received no cancellation while that request was pending.
Seven immediate insertions worked. Four explicit retries and six
automatic cancellations preserved `other`. Each group included one
launch through the Zed CLI. This isolates the single-file failure.
It leaves cross-file freshness unresolved.

### Checking server shutdown

All 100 retries recorded a shutdown response. The relay recorded
17 complete stops, 55 incomplete stops and 28 without a stop record.
Six incomplete stops reported server exit code 1. Five traces ended
in a partial line. The replay excludes those fragments from decoding.

In 24 additional launches, Zed returned zero and left no server running.
All 24 initial jumps and eight jumps after restart selected `larger`.
We checked Linux wait results for each child PID. Twelve direct launches
and four restarts produced 16 server processes. Two exited normally.
**14 ended with SIGKILL**, including all eight on quit, three of four
on Stop Language Server and three of four on Restart Language Server.

In the other 12 launches and four restarts, Zed started a recorder
that launched the server. All 16 recorders ended with SIGKILL. Their
servers' exit statuses are unknown. All 16 recorders logged a shutdown
reply and five logged forwarding `exit`.
[Zed's shutdown sequence](https://github.com/zed-industries/zed/blob/3b41dc26161f439597e42a189131869c46775d8c/crates/lsp/src/lsp.rs#L1204-L1272)
can send a kill signal after queuing `exit`. A process may already
have exited when the signal is sent. Tracing can affect timing.

## IntelliJ IDEA

The [Kotlin adapter](https://github.com/denbezrukov/rattle-tools/pull/23) ran with JDK 21, LSP4J 0.24.0,
selected platform code, substitute IDE services and the real Rust server.
The harness recorded 1,135 sessions across ordinary use, delayed delivery,
concurrent sessions, hidden edits, rapid reopen and restoration. All 15
policy tests passed. Seven deliberately faulty builds failed their controls.
The restored build passed 78 sessions included in that total.

The offline Gradle tasks `test`, `buildPlugin` and `runIde` each exited 1
before an IDE test ran. The SDK for unified IDEA 2026.1.4 was unavailable.
Use the [sandbox instructions](../../editors/intellij/README.md) with the
official SDK and LSP module. Check loading and both native fixture tests.
Disable automatic saves. Observe selection, actual insertion, discard,
hidden dirty tabs and same-path isolation in separate processes. Check the
first visible result during dirty replay and repeat the missing-capability
case. The development ZIP has no native installation verdict.

## Workspace and CLI

The [qualification commands](../superpowers/plans/2026-12-20-live-contract-navigation.md#task-20--qualify-the-common-foundation)
ran on a clean, read-only checkout with staged dependencies in a private
network namespace. Rust and Cargo 1.100.1 passed formatting, Clippy with
warnings denied, rustdoc and all 249 named tests in each of debug and
release. No test was skipped. The normal dependency tree contained only
`rattle-tools-core`. The two empty host unit and documentation suites add
nothing to the count.

Each input ran twice through `check --pair --workspace DIR --json`.
The reports had scope `pair`, identical bytes per case and empty stderr.
The originals and test copies retained their input hashes. The editor
trials used disposable profiles and copies with Auto Save off. No test
observed a save to the original pair or execution of a project command.

| Input | Exit | Observed diagnostics |
| --- | --- | --- |
| Base | 0 | None |
| Remove | 1 | `spec.missingMember` at caller bytes [376,382) and [740,746) |
| Break | 1 | `syntax.expectedExpression` at caller bytes [634,635) |
| Unavailable | 2 | `scope.unavailable` for the missing provider |
| Both | 2 | `scope.unavailable` and `syntax.expectedExpression`, matching [check.json](../../fixtures/m1/check.json) |
| Restore | 0 | None, byte-identical to Base |

Remove deletes provider bytes [150,222). Break deletes caller bytes
[634,643). Both combines Break and Unavailable. The
[13-state transcript](../../fixtures/m1/session.jsonl) fixes the pair,
versions and expected answers.

## Timing on Linux

The [measurement driver](https://github.com/denbezrukov/rattle-tools/pull/22) ran again on the tested tree.
These values are **medians of six p95s in microseconds**. Each run used
100 validated warm requests per operation and engine, after warmup.
All 6,000 warm observations completed. None were stale, canceled, missing
or incorrect. The stdio timer includes the server round trip, excluding
editor rendering.

| Engine | Definition | Completion | Break | Remove | Undo |
| --- | ---: | ---: | ---: | ---: | ---: |
| library | 96.9 | 101.2 | 95.0 | 80.9 | 80.7 |
| stdio | 458.6 | 510.3 | 466.6 | 500.4 | 517.2 |

The shared Debian 13 host ran Linux 6.18.64 on an Intel Xeon Platinum
8573C with a four-CPU quota and 32 GiB memory limit. Median cold starts
were 3.046 ms for the library and 4.496 ms for stdio. After 100 cycles
the median resident increases were 70 and 140 KiB respectively. The
highest recorded process high-water marks were 1,684 and 2,828 KiB.
In three identical-build pairs, 24 of 30 p95 comparisons moved by more
than 10% in either direction. Keep these observations separate from the
required baseline. See [the method](m1-measurements.md) for units, work
counts and reproduction.

## Builds

The [M0 policy](../factory/README.md), [trusted checks](../../tools/m0)
and [lockfile](../../Cargo.lock) are pinned to the tested product. The three
adapter directories matched their reviewed heads. The Linux server and
test relay matched their earlier bytes. The two VSIX files had different
container hashes and identical contents and file attributes across 242
entries. The installed Linux trials here used the rebuilt VSIX.

| Component | Source |
| --- | --- |
| Server and relay | [`1276297`](https://github.com/denbezrukov/rattle-tools/commit/127629759d1b36b9cb65dda510bc1ca3fae311fd) |
| Measurement driver | [`1f1ea9b`](https://github.com/denbezrukov/rattle-tools/commit/1f1ea9be5d7ead1d6500273d2ec2751f06578faa) |
| VS Code 1.151.1 | [Stable build](https://github.com/microsoft/vscode/commit/5333c1dd678257d8b3d71cbd683e0923ad2d3d0d), language client 12.0.0, local Rattle TextMate grammar and upstream AnTT |
| Zed 1.33.0 | [Stable build](https://github.com/zed-industries/zed/commit/3b41dc26161f439597e42a189131869c46775d8c), extension API crate 0.7.0 and [patched Rattle grammar](https://github.com/IVRZ-da/tree-sitter-rattle/tree/3ca2061cbe8233fb4fdb7d830417c1709bb6400a) |
| AnTT grammars and source pair | [Rattle revision](https://github.com/anthropics/rattle/tree/3237c1496bb7566637d2bacf51c67d8c984d4e56), TextMate for VS Code and Tree-sitter for Zed |
| IDEA harness | [Platform sources](https://github.com/JetBrains/intellij-community/tree/456919a9624bae72ac12efafc35d2b916cb0c5c5), Kotlin 2.3.20 and Gradle 9.9.4 |

Git tree `209945964c4b6bf99e30df8249d32e46fc55fbe6`. The following identifiers use SHA-256.

```text
5fae61c71362132ebc10628ace04971f7331288218f97baa13cdc8b43e789ab2  Cargo.lock
777db0a469bb5718cacbe9a190ffea6436d2416f23f1ecf4894af8cf3fb43126  session.jsonl
87953991114ce9f3e4e0020be6f7086228052463994c48a415e2dcdb613a469e  rattle-tools
53e93846c6694c418c623c628094379dcedc57ce2aabdfb1d826d58c2dd296fb  delay_proxy
8e241eab36816e89e486e9b8835c34469514cd3013145fb859191300f346fa79  measure_pair
6aec94f63d9c85b4372a7696e390fa1d7ca9738e1b1df4c21caa6f2f838e0905  corrected VSIX
bdfb8d07a9f5f6ef9fb7af5306bfa705c42419d76f662688ff5797de7b58de79  rebuilt VSIX
737ee9d4df6ac3a16b36c41df17f09675f355062b5b46c8281bf49deb4cb91ce  extension.js
2746b263e1ba9294d127ac0d52dfcf902b4fe9a9c93ba7607bd0f9384507d9cb  Zed trial ZIP
5ebc66a6f57817ba26612c68de96407d105f39fc46d640c396d78b8eb4b10ba0  extension.wasm
ea81e5c59ef2f880fac7262cd627e1985ee10d086135683f1db3636ee805034c  rattle.wasm
421391bc16e1cd3ae2602092dead8474d2e86eba758c38625a38eaa2795faf52  antt.wasm
6458285f70f9257c436bb12942d87232ade39af60d711ce419203470b7f3fd6e  IntelliJ development ZIP
09b2bcbc1b8ebc4c27c895f84b04f264eda2e69f3898260b6b9fb7757a403e6d  IntelliJ plugin JAR
```

## Private replay

The [editor procedure](m1-editors.md) keeps raw captures private. The
maintainer received `rattle-tools-integration-0d65996.zip` separately.
Verify SHA-256 `5ccd8d10a210ebd894aaa53a9eb7eaf050eaa9ea6cd024ade10d296b1fedbe4d`
before extraction. From the extracted directory run
`python3 -I -B verify.py --controls` with Python 3.11 or newer. This
rechecks the recorded outcomes, including failed cases, without starting
an editor.

| Evidence | Path inside the archive |
| --- | --- |
| Host identities, inputs, tests and CLI | `environment.json`, `identity.json`, `workspace.log`, `cli/runs.json` |
| [VS Code](#vs-code) | `vscode/index.json`, `vscode/direct/installation/`, `vscode/profiles/`, `vscode/restarts/` |
| [Zed](#zed) | `zed/completion.json`, `zed/restarts.json`, `zed/back-after/`, `zed/windows/` |
| [IntelliJ IDEA](#intellij-idea) | `intellij/run/totals.json`, `intellij/run/traces/`, `intellij/gradle-*.log` |
| Timing and images | `timings/1a.jsonl` through `timings/3b.jsonl` with matching metadata, `screens/` |

The follow-up archives use the same private procedure. Check SHA-256
before extraction. Run each command inside its own extracted directory.

| Archive | SHA-256 | Offline replay |
| --- | --- | --- |
| `rattle-tools-zed-refresh-0d65996.zip` | `6b1c6297050493dd41d24f8e443f206f2980c35dad6362f4328d94744876250d` | `python3 -I -B verify.py --controls` |
| `zed-completion-control.zip` | `09ec6df097d08c5208f8ad8ba63c208857089fab2f047920fdaae0a4168f8f6f` | `python3 -I -B verify.py` |

The external report check refused an incomplete inventory when a required
row or result was removed from a disposable copy. Restoring the report
passed the inventory check. The open failures and missing native evidence
still block sign-off. Repeat affected trials if the product, tests,
configuration, policy or fixtures change.
