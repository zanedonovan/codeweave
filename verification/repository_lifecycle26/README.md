# Explicit initialized scope and publication receipts (phase 26)

Pinned original source: `0be8aa41994daa80a3f2262bed4c6ff12dc4494b`.
OpenSpec change `initialize-explicit-repository-scope`; owner source
`643ba0e00fa284ed3c3b805671d6b8bd8c561a73`. This is a changed
operational comparator, not a rescore of the previous fixture adapters.

```sh
cargo build --offline --locked -p cg-core --example graph_query_probe
cargo build --offline --locked -p spannercg --features verification-probes \
  --bin codeweave --example archive_observation_probe
python3 verification/repository_lifecycle26/run.py \
  --upstream ../upstream --cli target/debug/codeweave \
  --probe target/debug/examples/archive_observation_probe \
  --graph target/debug/examples/graph_query_probe --out observed.json
python3 verification/repository_lifecycle26/controls.py \
  --cli target/debug/codeweave --out controls.json
cargo test --offline --locked -p cg-core --test navigation_contract
```

All 19 selected declarations (43 static expect expressions) are original
whole bodies. The independently parsed pinned selection includes fourteen
`foundation.test.ts` and five `status-json.test.ts` declarations.
Their original assertions are unchanged; only the native transport maps
initialization to explicit `setup --create-repo r` and clear to a
revision-guarded actual local command. Known-empty graph read methods use a
real checked archive rather than treating an unknown repo as empty. Native
repository timestamps and scan facts are actual persisted values.

The pre-epoch owner replay (`observed-pre-epoch.json`, executable
f7db66f094344b6abd23742655040b074f7e9565f14abab437d6c6130c45b7d7)
measured 19/19 original, 16/18 genuinely attempted native (43 and 34
executed matchers respectively). All 14 foundation cases, status timestamp
#64 and reconciled policy scan #121 pass. Literal version assertions #81/#90
remain red (actual 0.1.0 versus upstream 0.1.19). Status #140 deliberately
writes a staged original-only schema marker; no native counterpart is
fabricated. It remains original-only (two original assertions). Never merge
these repeats into the previous same-transport denominator. The unchanged
phase21/24 adapters and immutable receipts remain authoritative for their
original operations, including their raw differences; this phase verifies
the newly explicit initialized-scope capability separately.

`controls-pre-epoch.json` records six genuine process/SQLite controls,
including an absent scope and duplicate refusal; an actual four-file scan
(one supported indexed, one binary, one oversized and one unsupported);
an owned writer killed while blocked behind a real SQLite BEGIN IMMEDIATE
transaction, with lease release and unchanged data; a stale and trigger-aborted
clear, pinned and fresh readers, sibling repo preservation and logical
source removal; warm/fresh publication; a no-op scan observing a new
unsupported file while the persistent prior receipt does not change.

The complete core navigation contract run was 21/21. Its new tests use actual
SQLite file-backed read views, positive and removed raw cache/reference/node/
edge/qualified/FTS/provenance rows, reserved marker refusal, real scan
receipt consistency and schema/revision/size mismatches. A true zero-file
scan remains published. These are not assertions about physical secure
erasure, all language semantics, or a fresh checkout.

Final integrated candidate results are recorded separately. No release,
100% coverage or literal backend equivalence claim.

Final stamped `.69` product `3f9f53f` (tree
`dff9fd4103d8f4bba83310b260244bbcb979a562`). `observed.json` and
`controls.json` were generated on CLI SHA
`028fa2d3698a3fbd01e629c1fb1eb0c5f67575b9fc4f09a2ed3fff8396eedb6d`
using its supplied archive and graph probes. All 19 original / 18 native
attempts have identical measured case outcomes to the pre-epoch run.
All six operational control observations match. The two selected compiled
mutations independently passed both baseline checks and killed both mutants
(rc 101); see `mutations.json`. Final workspace-wide independent qualification
remains separate.
