## Why

The P207 native packaging regression in run 51964944291 rejected the reviewed declaration-only core module root after one new module declaration changed its exact source digest.

## What changes

Refresh the pinned digest for the exact reviewed module root only. Verify the executable implementation remains a separately required counter-bearing source file.

## Impact

Evidence-only correction. No production Rust, coverage instrumentation, counter grouping, inventory, 100% threshold, operational control or release gate changes.
