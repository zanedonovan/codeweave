## Why

Compiler-valid C and C++ declarations may omit the array extent when an ordinary positional initializer establishes it. The existing bounded callback source-value profile does not recognize these forms.

## What Changes

- Reuse the existing direct function-pointer and static two-field registration table proof when an exact nonempty positional list determines the omitted extent.
- Preserve all provider, signature, raw-reference and compiler-authority gates.

## Impact

C/C++ source-value graph derivation only; no runtime dispatch, ABI or original raw parity claim.
