## Why

Six original Pascal resolution bodies do not reach an asserted same-unit method. An original Go body expects a selector on an invalid multi-result expression, while the compiler-valid corrected unpack is also missing.

## What Changes

Add conservative declaration-based Pascal statement receivers and Go short tuple binders. Preserve the literal invalid expectation as red, separately from corrected source evidence.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `graph-semantics`: bounded same-unit and unpacked receiver navigation.

## Impact

Local indexer; no database format, network, CLI or protocol changes. Existing raw-vs-published semantics retained.
