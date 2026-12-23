# Phase 20: first workspace result

At `1d7cc11be0e7ddbd7bcfd934957fb3e943595c65`, Cargo linked all 77 native test executables. Its first run recorded **610 passed, 8 failed**, including storage errors during SQLite fixture writes. LLVM rejected truncated profile files. No coverage percentage or external acceptance result is claimed from that attempt.

With at least 1.84 GB of free space before every test executable, an [independent functional replay](replay-linked.py) of the exact 77 linked executables recorded **617 passed, 1 failed, 0 ignored**. This replay did not collect coverage. Cargo's five original doctest suites each contained zero tests. The remaining failure was in an authored Rust test, not a pinned upstream body: it expected a symlinked config to yield no repository ID, but the SDK returned an error rather than follow or ignore it. The [exact previous assertion](../../project_policy/selector-historical-failure.json) and [same-CLI file-access and rollback controls](../../project_policy/selector-contract-1d7cc11.json) remain visible.

[Attempt counts and per-executable hashes](attempts.json). The follow-up `94abbb49374b1f8b5442ea02f512cca80be43534` changed one crate test and documented the stricter contract. No production Rust or lockfile changed. No old profile is eligible for the follow-up run.
