## Why

The established Java compiler dispatch bridge withholds an entire method family when definition occurrences, symbol information or forward relationships are ambiguous. Existing focused tests cover family sizes, malformed type identities and source/artifact staleness, but do not exercise artifact-only ambiguity and preservation of an unrelated method family through actual publication.

## What Changes

Add a dedicated actual index/restore test with authored compiler-wire counterfactuals and qualify a compiled mutation of the exact uniqueness predicate.

## Impact

Verification only; no product behavior or parity numerator change.
