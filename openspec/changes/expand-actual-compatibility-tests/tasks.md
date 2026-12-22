## 1. Capture the contract
- [x] Pin four original test files, preserve their bytes and identify all 14 original bodies.
- [x] Implement separate temporary Vitest lanes; native lane delegates observations to CLI/SQLite, not the original scanner.
- [x] Record original and frozen phase-six outcomes before product changes: `verification/portable_bodies/phase6-baseline.json`: reference 14/14, native 13/14; original Android expectation rejects the included layout path.
## 2. Implement and verify
- [x] Repair the Android red baseline with cold/warm native controls: product commit `dae6dd2`, two tests in `crates/indexer/tests/android_resource_selection.rs` passed.
- [x] Run unchanged original/native predicates and targeted semantic mutants: `verification/portable_bodies/phase7-candidate.json` (14/14 in both); `phase7-mutants.json` (three killed) in the same directory.
- [x] Independent read-only source/tests review approved verifier `c2a4148` and Android correction `dae6dd2`; `openspec validate expand-actual-compatibility-tests --strict --no-interactive` passed.
- [ ] Integrate with independent final quality receipts and obtain reviewer acceptance. Leave this change active unless that review closes it.
