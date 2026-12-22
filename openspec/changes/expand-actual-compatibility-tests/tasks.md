## 1. Capture the contract
- [x] Pin four original test files, preserve their bytes and identify all 14 original bodies.
- [x] Implement separate temporary Vitest lanes; native lane delegates observations to CLI/SQLite, not the original scanner.
- [x] Record original and frozen phase-six outcomes before product changes: `verification/portable_bodies/phase6-baseline.json`: reference 14/14, native 13/14; original Android expectation rejects the included layout path.
## 2. Implement and verify
- [ ] Add failing native regression for any measured selection gap and a negative control; implement only verified repairs.
- [ ] Run unchanged original+native predicates, direct native regressions, and targeted mutations (when meaningful); record actual red/green outcomes and constraints.
- [ ] Obtain independent source/test review and verify OpenSpec validation.
- [ ] Integrate with independent final quality receipts and obtain reviewer acceptance. Leave this change active unless that review closes it.
