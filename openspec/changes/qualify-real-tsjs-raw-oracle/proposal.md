## Why

The pinned original's TypeScript kernel parity suite names six real source files beyond its small torture fixtures. The existing native literal corpus does not exercise those exact real source paths, leaving practical raw extraction shapes outside the recorded comparison.

## What changes

Add a compact independent JS/WASM oracle and exact licensed source fixtures for those six paths. Compare `extract_raw` node, edge and unresolved-reference multisets via stable count and digest, retain duplicates, report differences per file and keep runtime code unchanged.

## Impact

QA only. A matching real-source case is not an unchanged-original hosted declaration, a native-addon comparison, a measured coverage gain or a release gate waiver.
