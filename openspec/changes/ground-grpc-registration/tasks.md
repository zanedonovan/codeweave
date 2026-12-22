## Implementation

- [x] Verify actual generated service/descriptor/handler structure against pinned vendor source and register a hand-written implementation in a separate Go package.
- [x] Implement a source-bound, typed, noncall registration relationship. No fallback method calls.
- [x] Test absent/mismatched/ambiguous registration and package, message signature, SCIP, and warm retraction.

## Verification

- [x] Run pinned original and Rust CLIs on the literal malformed mock and a source-corrected project, recording exact endpoints, types and package boundaries.
- [x] Verify fixture with Go tooling where available; record limits, targeted mutants and independent read-only review.
- [x] Validate using OpenSpec strict.
- [ ] Archive only after independent integrated acceptance.

## Acceptance evidence

- Source/fixtures: `2ac7d5d`; `cargo test -p cg-indexer --test grpc_registration` runs six named groups. `registered_unary_service_uses_real_descriptor_and_normalized_message_types_not_fallback_calls` checks the explicit-positive, public queries and warm removal/recovery. `literal_vendor_fallback_methods_are_not_real_implementation_calls` covers the exact unsound original; the wrong registrar/signature, duplicate/go-module, descriptor escape and SCIP tests cover rejected or stale evidence.
- `verification/grpc_registration/{observe.py,observed.json,witness_test.go}`: exact pinned source, frozen old Rust, new Rust, regenerated files, and independently executed, distinct Go gRPC responses on registered/removed/mutated input. See that directory's README for explicit scope.
- Selected mutation evidence: `verification/grpc_registration/{mutate.py,mutants.json}` (8/8 compiled mutants caught; not exhaustive). Read-only review of the production slice confirmed the descriptor escape correction; direct comparative receipt `58466d1`, integration `99eade5`.
