## Why

Direct standalone Luau imports can name a nested relative source path. The current kernel preserves that raw literal, but graph navigation is limited to one sibling component.

## What Changes

- Extend the existing bounded held-source proof to canonical nested relative components on Linux.
- Preserve the raw import, possible-source-target metadata, compiler authority vetoes, and compile-only uncertainty.
- Qualify nested path competitors, ignored project markers, and warm/fresh/no-op behavior against actual CLI fixtures.

## Impact

Indexer graph derivation, focused tests and navigation parity. No Roblox manifest inference, runtime loader verification, alias expansion or unchanged-original test credit.
