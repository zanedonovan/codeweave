## Why

The existing measured workspace report identifies files with missed branch outcomes but omits their source coordinates. Repeated speculative test additions are inefficient when actual uncovered predicates can be identified without a second workspace build.

## What changes

- Add a separately published optional bounded missing-branch coordinate receipt from the same existing merged LLVM profile and executable roster.
- Reconcile exact per-file official totals and hits; associate only unique, valid physical branch spans with the unchanged tracked source. Explicitly count any unattributed outcomes.
- Retain relative Rust path, source SHA, source byte coordinates, Boolean outcome hits and region kind only; never publish raw export, source text, log content or absolute paths.

## Impact

Verification diagnostics only. Existing official coverage summary, denominators, established exclusions and 100% gate are unchanged. No measured workspace coverage gain is implied.
