## Why

Strict process ownership is part of trustworthy comparative verification. An unreferenced helper can outlive an otherwise successful Vitest process. A successful reporter alone does not establish process custody.

## What Changes

- Add an optional verification-only runner that closes the exact authenticated esbuild service after normal Vitest shutdown and checks the actual child exit and close.
- Keep original test bytes, configuration, assertions, exit status, and ordinary portable lane behavior unchanged.
- Require an independently guarded actual process receipt; an unknown adopted child still rejects.

## Impact

- Affected specs: quality-parity.
- Affected code: verification/portable_bodies only.
- No product runtime change, dependency addition, changed historical receipt, or automatic release claim. A changed verifier source is a new harness identity and requires fresh actual comparisons.
