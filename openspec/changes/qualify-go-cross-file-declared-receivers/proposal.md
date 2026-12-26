## Why

Ordinary Go receiver types and methods often live in different source files of one package. The current bounded typed selector bridge withholds these exact local declaration calls even when the declared type and method owner are unambiguous.

## What Changes

- Reuse existing Go CST receiver and member facts for an explicit, import-free same-package cross-file profile.
- Require a complete bounded held-directory census of ordinary `.go` siblings and verify admitted source identities before publishing.
- Connect exact supported parameter or receiver-field calls to their declared methods while preserving same-file behavior and raw reference coordinates.

## Impact

Local Go source navigation on Linux; graph derivation, focused tests and compiler-only controls. No general Go build/package/type checker, runtime dispatch proof or changes to existing same-file resolution.
