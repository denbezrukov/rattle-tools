# M1 source fixtures

These are unmodified test inputs from [anthropics/rattle at
`3237c1496bb7566637d2bacf51c67d8c984d4e56`](https://github.com/anthropics/rattle/tree/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/tests/programs/separate/a).
Each path below is relative to `rattle/tests/programs/separate/` upstream
and to this directory in Rattle Tools.

| File | Bytes | Git blob |
|---|---:|---|
| [a/src/lib.rt](a/src/lib.rt) | 1,323 | `c036b08b5dd022f51c2407de0084afdebe561ef9` |
| [a/specs/Lib.antt](a/specs/Lib.antt) | 222 | `40da35cf50d32c965fb98c8b64a2a478716e3cf9` |

The [fixture contract](../../docs/superpowers/plans/2026-12-20-live-contract-navigation.md#fixture-contract)
uses UTF-8 byte offsets with LF line endings. To check the raw bytes from
the repository root, run

```sh
git hash-object --no-filters fixtures/m1/a/src/lib.rt fixtures/m1/a/specs/Lib.antt
```

Both files retain their original copyright and Apache-2.0 headers.
Copyright 2026 Anthropic PBC. The upstream [LICENSE](LICENSE) and
[NOTICE](NOTICE) are reproduced here for these fixtures. Rattle also
publishes [third-party credits](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/NOTICE)
for the wider project.
