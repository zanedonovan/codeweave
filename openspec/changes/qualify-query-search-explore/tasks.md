## 1. Product and acceptance

- [x] 1.1 Run the 23 unchanged original parser/distance bodies on both production backends; validate byte hashes/selection.
- [x] 1.2 Exercise SQL filters/typos/real limit-1 handwritten-vs-generated/exact ordering, zero and multiple results, Unicode boundaries, invalid field values and scoped namesakes.
- [x] 1.3 Run original spelling cases; exercise normalized qualified lookup plus wrong-module and filter/path decoys through real explore.
- [x] 1.4 Compare original six-file explore fixture against native, report UTF-8 compact payload and meaningful source/edge/line evidence, enumerate renderer-only differences.
- [x] 1.5 Obtain independent read-only review and retain focused mutation/fault controls; keep global acceptance separate.

## Evidence

- 1.1/1.3: `verification/query_explore/body-observed.json` binds source bytes, bridge executable and all 43 AST declaration sites. Native measured 23 parser/distance plus 3 spelling tests (50 static expect sites); all 26 passed. The other 17 are recorded as reference-only.
- 1.2: `crates/core/tests/contract_boundaries.rs` exercises real scoped SQLite read-only search, pre-limit ordering, two-vs-one edits and a same-named native registration-site/method. Matrix covers zero and unbounded budget, surrogate pairs and case sensitivity.
- 1.3/1.4: `verification/query_explore/public-observed.json` records public MCP observations from both products, wrong-module and missing-source controls. Source-byte counts are not token measurements. Upstream's line-number-off toggle does not disable native JSON line numbers.
- 1.5: Independent read-only review accepted product 3502a99 and test-only supplement a437253. Six selected compiled mutants: five caught before adding a case-only control; six after it. Both receipts remain in `verification/query_explore/`. This is not exhaustive mutation, worldwide spelling recall or full product parity.

## Integrated acceptance (release owner)

- [ ] Rebuild and replay the recorded scenarios at the separately frozen release candidate before archiving.
