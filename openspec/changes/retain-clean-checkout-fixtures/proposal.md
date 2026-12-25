## Why

The public source snapshot omitted authored Kotlin/Java/JSON fixtures required by the Rust `native_mobile` test, and three Go SCIP replay fixtures. A clean checkout fails before native tests can run.

## What Changes

- Restore the exact existing synthetic fixture inputs from their original authored commits.
- Check the tracked, physical inputs of repository-relative compile-time Rust includes and the existing replay fixture families before native CI compilation.

## Impact

Test and verification inputs only; no new graph behavior, reference exceptions, release gate relaxation, or private evidence publication.
