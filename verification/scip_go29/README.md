# Exact Go SCIP source names

The checked-in Go compiler regression fixture in
`crates/indexer/tests/fixtures/go-compiler/` remains unchanged. This lane adds
a separate actual compiler artifact using official scip-go **0.2.10** and the
verified retained Go **1.23.12** SDK. The archived prior producer fixture used
Go 1.27.5. The producer's official archive checksum is
`880cc963e16bdf0e38fe624b8ed278eeddce32efd81056375a00dc1b6a0cfc93`.
The actual Go compiler and emitter ELF digests are recorded in the receipt.
The attempted official Go 1.27.5 download returned HTTP 404; no alternative
unverified SDK was substituted. The restored Go 1.23.12 was already pinned
and verified in earlier local QA.

The fixtures are authored inert source. The actual Go compiler builds them
offline; no analyzed project is executed. The real producer emits distinct
`Wallet#Pay().` and `Peer#Pay().` Method descriptors and the direct interface
member `Payer#Pay.` Term descriptor. This lane does not change the existing
Method-only source invocation classifier or infer runtime dispatch.

The separate counterfactual artifact moves exactly one genuine Wallet
definition occurrence to the actual same-symbol recursive use. It retains
all other decoded fields. The original, altered and regenerated moved
artifacts are kept local, not checked into this receipt. An initial
preflight artifact metadata check rejected an output argument containing a
local filesystem path; the final producer writes a relative output name
inside its isolated fixture and retains the actual rejected receipt
separately. No assertion credit is assigned to that setup failure.
The compiler may produce metadata/order differences when regenerated;
comparison binds each actual artifact digest and exact source evidence,
not a fabricated deterministic protobuf.

With the verified local producer, Go SDK and exact prior decoder installation:

```sh
python3 verification/scip_go29/produce.py "$SCIP_GO_HOME" "$GO_HOME" \
  "$SCIP_PROTO_DEPS" "$DEDICATED_GO_CACHE" "$NEW_ARTIFACT_DIR"
python3 verification/scip_go29/public.py "$OLD_CLI" "$FROZEN_CANDIDATE_CLI" \
  "$NEW_ARTIFACT_DIR" "$QA_OUT"
python3 verification/scip19/run.py "$PINNED_UPSTREAM" "$SCIP_INSPECT" \
  "$FROZEN_CANDIDATE_CLI" "$FULL_RAW24_OUT"
python3 verification/scip_python27/repeat.py "$PINNED_UPSTREAM" \
  "$PRIOR_RAW24" "$FULL_RAW24_OUT" "$FIXED13_OUT"
python3 verification/scip_go29/mutate.py "$FROZEN_REPOSITORY" \
  "$EXACT_PRODUCT_COMMIT" "$MATCHING_NORMAL_TARGET" "$SELECTED_MUTANT_OUT"
```

The previous actual source/profile evidence and the fixed original
SCIP-body cohort (13 declarations, 50 static assertions, drawn from the 24
original cases) remain separate. Authored exact range, owner, compiler
artifact, migration and selected mutations do not add original-body parity
credit. Selected mutants do not establish whole-program mutation coverage.

The actual pre-epoch observations are in [observed/preflight-binding.json](observed/preflight-binding.json):
20 live source checks, original 24/24 and native 13/24 identical to the
entire previous case vector, fixed 13 still 6/13. Three named selected
compiling faults were killed after two passing unchanged named baselines.
The pre-epoch result does not yet claim the final derivation migration.

The immutable local .72 owner replay is bound by
[observed/final-binding.json](observed/final-binding.json). Actual Go compiler
builds succeeded twice, and 22 live checks include same-source derivation
migration and a held old reader. The entire previous 24-case original
vector remains unchanged (24/24 original, 13/24 native; fixed 13 still
6/13). Three actual stage selected kills are carried forward only after
checking the unchanged selected source, locked manifests, driver and
direct dependency artifact hashes. No newly compiled final mutants or
new original-body parity credit are claimed.
