## Why

Explicit C++ positional registration tables can provide the same declaration-level function value evidence as the already-supported C table shape. The current C-only branch preserves natural C++ function-value references but withholds navigation.

## What Changes

- Reuse the exact explicit struct/table source proof for C++ aggregates in the existing dialect-specific shared-header provider.
- Preserve the C rules, C++ ordinary positional syntax and actual dialect-specific prototype semantics.
- Do not infer overload resolution, layout variants or runtime pointer dispatch.

## Impact

Local C/C++ source value navigation and focused raw reference/authority tests, graph derivation. No new runtime or whole-original parity claim.
