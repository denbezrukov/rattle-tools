# Measuring the M1 pair

This development benchmark asks how long it takes to get a **correct** answer
for `src/lib.rt` and `specs/Lib.antt`. It covers a single local pair. It
does not measure editor rendering, indexing a project or checking a proof.

## Reproduce the trial

Prepare the locked dependencies and use a clean checkout with the pinned Rust
toolchain. Run the tests and build once at the repository root. Supply the
trusted binary you just built. The driver accepts relative paths, resolves
them locally and refuses a binary inside the fixture. It never searches PATH
for the server.

```sh
set -eu
cargo test --locked --offline -p rattle-tools --test measurements
cargo build --release --locked --offline -p rattle-tools --bin rattle-tools --example measure_pair
dir=$(mktemp -d)
for pair in 1 2 3
do
    for half in a b
    do
        target/release/examples/measure_pair --root fixtures/m1/a \
            --server target/release/rattle-tools --samples 100 --cycles 100 \
            > "$dir/$pair$half.jsonl"
    done
done
printf 'Retain the six files in %s\n' "$dir"
```

Record the following alongside each output. Keep failed attempts too.

- Record the UTC interval, pair and order, exit status, hardware, available
  CPUs and memory, OS, power conditions, concurrent work and cache state.
- Save `git rev-parse HEAD`, `git status --porcelain`, `rustc -Vv` and
  `cargo -V`. Use `shasum -a 256` on macOS or `sha256sum` on Linux for
  both binaries, the driver source, Cargo.lock, the two [fixture files](../../fixtures/m1/README.md)
  and the raw output. Preserve a matching build and transcript.
- Check every exit code and the **last** line. Require `complete: true`, four
  zero failure counts and both engines. An interrupted or partial file
  cannot establish a result. The driver stops at the first fault. It emits
  the failure class and detail without computed percentiles for that run.

## What the timer includes

| Workload | Acceptance condition |
| --- | --- |
| Cold | Start a new process, initialize the pair, open the provider and caller and reach the correct definition. Filesystem caches may be warm. |
| Definition | At caller byte 740 in Base, resolve to the provider at bytes [161, 167), line 8. |
| Completion | Delete caller bytes [740, 751). At the resulting dot, offer just `larger` with an empty replacement at 740. The closing brace stays. |
| Break | Delete caller bytes [634, 643). Require one `syntax.expectedExpression` at [634, 635) on line 20 and the incomplete body pass in the library. |
| Remove | Truncate the unsaved provider to 150 bytes. Require exactly two `spec.missingMember` findings in the unchanged caller at [376, 382) and [740, 746). |
| Undo | Restore the provider at a newer version. Require a clear for the same caller with the current provider. |

The edits follow the [reviewed transcript](../../fixtures/m1/session.jsonl).
Each timed process starts with one cold jump. Each subsequent round runs
Definition, changes to Dot, measures Completion, restores Base, measures
Break, restores Base, then measures Remove and Undo. The first round warms
all five paths. Each later round contributes one valid sample per workload.
Setup and restoration reports have to pass as well. The command accepts
100 to 10,000 samples and cycles apiece.

**Library.** A separate copy of the example owns a real host session. The
child times the event, snapshot, full analysis, query where applicable and
the session's publication decision. The owner checks the pair stamp. The
driver verifies both versions, opening generations, source contents, pass
coverage and exact results. The warm timer excludes parent communication
and the subsequent result comparison. Cold time also includes the private
control pipe, startup, both opens, validation and receipt by the parent.

**Stdio.** A new `rattle-tools lsp --pair` process handles all requests on
that connection. The warm timer starts before constructing the outgoing
JSON and ends after decoding and comparing the last required response. It
includes serialization, transport, queues and any server delay. Neither
timer contains a synthetic quiet period. These are serialized foreground
requests without competing editor traffic.

A fresh sequence number identifies every query or new version. Versioned
diagnostics must arrive in provider then caller order when both are open.
Every nonempty diagnostic must also match both opening generations and
versions. A close produces a separate unversioned clear. An unchanged
caller's empty report alone cannot acknowledge Undo. The [server's batch
order](../../crates/cli/src/lsp/diagnostics.rs) supplies the evidence for
that case. Empty lists and query results carry no internal snapshot stamp.
A wire observation cannot distinguish identical replies that carry the
same identity.

Each `time` row records the engine, step, phase, iteration, sequence, pair
revision and nanoseconds. Compute nearest-rank p95 from the sorted `warm`
samples of one engine and step at a time. Use one-based rank
`ceil(0.95 × count)`. Keep `cold` and `warmup` out. Count cancellations,
missing replies or timeouts, stale identities and incorrect results
separately. A nonmatching frame fails the operation. There is no search
for a better reply later in the stream. Pipe waits have a five-second
limit, with bounded frames and queues. Use an outer job deadline as well.

## Memory and work

Each engine starts again in a separate process for this check. Record
resident bytes before opening either document. Open both, remove the
provider definition, verify the errors and sample the dirty process.
Close the provider, require the recovered caller, close the caller and
sample again. Repeat 100 times for the standard trial. Check the sequence
of `memory` rows, the PID within each run and the last closed sample.
The parent keeps the time series outside the measured process.

- Linux reads `VmRSS` and `VmHWM` in KiB from `/proc/PID/status`. Report
  the highest RSS sample and highest kernel high-water reading separately.
- macOS uses `/bin/ps -o rss= -p PID` at the same checkpoints. Its reported
  peak is sampled. The kernel high-water field is null. Native validation
  is still required. Transient peaks can fall between samples.
- Final minus initial RSS is signed. It includes shared pages and allocator
  retention. It cannot establish the amount of live source text or prove
  a leak.

The [session](../../crates/host/src/session.rs) reads the selected pair at
startup, uses open overlays and reloads one saved source per close. That
implies two logical loads per timing session and 202 per 100-cycle memory
session. The driver's preflight reads the pair once separately. Each full
analysis of Base, Dot or Break schedules six non-nested function bodies
in the [body pass](../../crates/core/src/body.rs). The example checks the
parsed body counts. These are derived counts for this fixture. They cannot
measure speculative work on arbitrary inputs or physical disk I/O.

## Linux development results

One build on 26 December 2026 used Rust 1.100.1, Debian 13, Linux 6.18.64
x86-64, a virtual Intel Xeon Platinum 8573C, a four-CPU quota with affinity
to CPUs 0–3 and a 32 GiB memory limit. The machine was shared. CPU frequency
and power were uncontrolled. Six invocations ran serially without network,
an editor, a tracer or a concurrent build in the sandbox. This was the
integrated product at `e89065f26dfa7194b0d2c212fdb3660051e5ae5f` plus
the two new Rust files below. The report was written afterwards.

| SHA-256 input | Digest |
| --- | --- |
| Release server | `87953991114ce9f3e4e0020be6f7086228052463994c48a415e2dcdb613a469e` |
| Release example | `8e241eab36816e89e486e9b8835c34469514cd3013145fb859191300f346fa79` |
| [Example source](../../crates/cli/examples/measure_pair.rs) | `efa5bc2875d80f8b3e76005da626a6f745ba45ee21dde4dfaf1a0d955f254b7c` |
| [Measurement tests](../../crates/cli/tests/measurements.rs) | `b4bab616775333c2bda41d4cbc7d37dd5f61c0803be10b11369af4acc3dff62f` |
| Caller | `3358c5f6822314498de226de4d22d1182e9aa808eed7e2214ea9990f88a4cf13` |
| Provider | `89dff0d97fd2cbc09c2be47e1d37164e7a1b72ed84bab97a9c0c52234746f377` |

All 6,000 warm measurements, 60 warmups and 12 cold jumps passed. There
were no canceled, missing, stale or incorrect observations. Each warm
column is the p95 of 100 observations in **microseconds**. Cold time is
in **milliseconds**. The last three columns are the kernel high-water
reading, final closed RSS and signed change, all in KiB. Each row has
a separate 100-cycle memory run.

| Engine | Pair | Cold ms | Definition µs | Completion µs | Break µs | Remove µs | Undo µs | Peak | Final | Change |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| library | 1a | 2.630 | 76.8 | 91.5 | 94.3 | 77.6 | 82.8 | 1652 | 1652 | +64 |
| library | 1b | 2.435 | 73.9 | 100.0 | 101.7 | 86.7 | 111.0 | 1676 | 1676 | +64 |
| library | 2a | 3.050 | 97.9 | 114.8 | 98.2 | 117.5 | 108.2 | 1680 | 1680 | +64 |
| library | 2b | 3.269 | 77.8 | 73.2 | 74.3 | 122.3 | 88.5 | 1660 | 1660 | +64 |
| library | 3a | 2.590 | 79.5 | 75.1 | 99.1 | 89.4 | 76.7 | 1688 | 1688 | +64 |
| library | 3b | 2.487 | 57.6 | 72.1 | 75.2 | 73.9 | 102.3 | 1696 | 1696 | +72 |
| stdio | 1a | 3.626 | 365.8 | 455.6 | 539.4 | 356.6 | 398.3 | 2560 | 2560 | +200 |
| stdio | 1b | 3.830 | 317.8 | 417.5 | 440.7 | 349.1 | 439.4 | 2624 | 2624 | +136 |
| stdio | 2a | 9.684 | 329.3 | 387.3 | 393.7 | 349.3 | 355.0 | 2504 | 2504 | +208 |
| stdio | 2b | 4.734 | 438.5 | 427.2 | 494.7 | 430.6 | 410.9 | 2632 | 2632 | +208 |
| stdio | 3a | 4.048 | 435.9 | 504.7 | 493.2 | 398.8 | 427.8 | 2632 | 2632 | +144 |
| stdio | 3b | 4.917 | 441.7 | 537.1 | 536.3 | 619.8 | 388.2 | 2624 | 2624 | +204 |

The median of the six stdio p95 values was 400.9 µs for definition
and 441.4 µs for completion. In pair 3 the same server took 55.4% longer
at p95 to report Remove in the second run. To estimate variability, we
repeated the same procedure in 50 additional pairs with the same binaries.
All 100,000 additional warm answers passed. Of 500 paired p95 comparisons
(two engines times five workloads times 50 pairs), 336 changed by more
than 10% in either direction relative to the first half. On this shared
host a single such change is weak evidence of a regression.

A separate untimed Linux trace recorded 205 successful reads of each
source, accounting for preflight, two timing sessions and two memory
sessions. A disposable instrumented build counted 4,866 body visits per
engine in the timing sequence and 2,400 per engine in the memory sequence.
The original release binary remained untouched. Forty-two deliberately
damaged or delayed streams failed in a separate test. The unchanged
stream passed before and after.

**Qualification stays open.** Repeat the three same-build pairs on the
fixed Apple Silicon host with the final integrated revision. For later
comparisons alternate baseline and candidate order within each pair.
Investigate reproducible changes above 10% against the same-build noise.
The [proposed budgets](../plan.md#how-to-decide-whether-it-works) apply
to the separate three-crate workload in milestone 2.
