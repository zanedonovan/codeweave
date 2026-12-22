## Implementation

- [ ] Verify actual generated service/descriptor/handler structure against pinned vendor source and register a hand-written implementation in a separate Go package.
- [ ] Implement a source-bound, typed, noncall registration relationship. No fallback method calls.
- [ ] Test absent/mismatched/ambiguous registration and package, message signature, SCIP, and warm retraction.

## Verification

- [ ] Run pinned original and Rust CLIs on the literal malformed mock and a source-corrected project, recording exact endpoints, types and package boundaries.
- [ ] Verify fixture with Go tooling where available; record limits, targeted mutants and independent read-only review.
- [ ] Validate using OpenSpec strict; archive only after independent integrated acceptance.
