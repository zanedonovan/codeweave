## 1. Baseline
- [x] Select complete original describe blocks, bind sources, verify a real reference lane.
- [x] Run same unchanged bodies on the pre-change Rust executable; report every failure.

## 2. Bounded fixes
- [x] Implement source-proven corrections for selected material failures with negative/ambiguity/SCIP tests where appropriate.
- [x] Independently review product and verify real application-facing behavior. Leave unmatched/source-contradicted originals explicit.

## 3. Verify
- [x] Run final unchanged bodies; record exact pass/fail plus provenance, target provenance and adapter limitations.
- [x] Add targeted resolver guard tests; five Go and three Nix injected faults killed. Inventory correspondence implemented separately by reviewer (792c0ac); exact integrated verification remains a distinct gate.
- [ ] Separate frozen independent acceptance; no full parity/coverage/token claim from these tests alone.
