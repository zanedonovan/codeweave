## Why
A maintainer currently needs a manual strict candidate run to measure workspace coverage, which also starts unrelated native and Homebrew jobs. A bounded coverage-only diagnostic makes the latest revision measurable without repeating those matrices or weakening release gates.

## What Changes
Add an explicit read-only `qa/coverage-*` push lane to the candidate workflow. Reuse the current workspace LLVM measurement, exact revision and inventory checks, and 100% line/branch evaluator. Preserve native, HEAD Brew, strict dispatch, and tagged draft behavior.

## Capabilities

### Modified Capabilities
- release-distribution: distinguish scoped coverage diagnostics from complete release evidence.

## Impact
Candidate workflow routing, routing tests, installation/QA documentation. No modification to coverage accounting, Rust product behavior, published assets, formula promotion, or provider inputs.
