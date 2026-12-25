# Verify internal Zustand action replacement

The existing source-qualified action guard refuses internal setters that replace a declared action. The prior focused test suite did not isolate this literal-key predicate from other escape checks. Add a dedicated actual index/restore test and qualify a compiled mutation of that exact guard. This is verification-only; no product behavior or parity numerator change.
