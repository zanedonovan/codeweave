## Delivery

- [x] Implement closed local Swift, Dart and C# source-bound nominal lookup, respecting language differences.
- [x] Exercise declared targets, false decoys, constructor eligibility, argument labels, inaccessible calls, same-name shadows, duplicates, warm changes and SCIP ownership.
- [x] Capture unchanged 70-body pair separately from positive corrected C# controls. Record actual compilers when available and limits. Run targeted compiled mutants and independent read-only review.
- [x] Validate this change with OpenSpec strict.
- [ ] Archive only following independent integrated acceptance.

## Evidence

- Source and unit/integration acceptance: `315584d`, `cargo test -p cg-indexer --test nominal_chains` (six groups). Original Rust+TypeScript 70-body pair, public navigation and real C# compiler controls documented under `verification/nominal_chains/`.
- Code review rechecked the actor isolation correction, constructor accessibility and foreign class private access. Seven of seven targeted compiled mutants killed with immutable `d7afe0d` dependencies in an isolated Cargo target; see `verification/nominal_chains/mutants.json`. Direct compiler/public evidence and full selected suite receipt `7b8faf7`; archive remains an integrated review decision.
