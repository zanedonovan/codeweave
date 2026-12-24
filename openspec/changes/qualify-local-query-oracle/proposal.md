# Qualify local SQLite query and index visibility against an independent source oracle

## Why

Codeweave is deliberately an offline, provider-independent implementation. The pinned upstream suite `__tests__/spanner-store.test.ts` gates its full test body on a real Spanner backend, but its beforeAll independently indexes a small, genuine TypeScript project into the production upstream `SqliteStore`. Fourteen still-unlinked declarations describe useful local contracts: exact node identity/lookup, counts, ordered adjacency, both-direction batch membership, file dependencies, navigation, search and delete/re-index visibility. A gated Spanner-to-SQLite equality assertion cannot become a native whole-body pass merely by substituting a local object.

We should measure these local contracts from source against the independent real SQLite implementation and real Codeweave CLI/SDK, preserving actual extraction and transport differences. Exact local snapshots should also support bounded metadata-only catalog and adjacency operations without pretending ranked search is an exact store lookup.

## What changes

- Add a source-pinned **local semantic projection** of the 14 specified original declarations (62 syntactic expect sites), using the exact three source files and actual upstream `CodeGraph.init/indexAll`, `SqliteStore` and `GraphTraverser`. The original TypeScript `as never` init config is ignored by the pinned implementation: verify actual admitted files/config diagnostics, not the ineffective supplied option. No Google service, provider stub, captured reference result injected into the candidate, or synthetic unchanged-body credit.
- First reproduce the actual old .74 behavior once the product is independently sealed. Reuse existing production `ReadView::nodes_by_ids`, status/files/search/node/traversal, `LocalGraph` and sync surfaces wherever their contract fits. Distinguish exact stored rows, admitted/normalized navigation, sparse qualifier publication authority, and ranked versus literal/LIKE lookup; document actual case, wildcard and bound differences instead of calling them universal parity.
- Only if actual old behavior proves a missing/incorrect local contract, add the small typed, read-only local catalog projection described in the design (exact node selection, scoped raw adjacency, complete counts). No schema change, derived-epoch bump, new general SQL/HTTP/MCP surface or unrelated resolver changes for a reader-only addition.
- Measure real source removal/restoration only with genuine initial outside→worker incoming edges and surviving main/base declarations on independently indexed source, pinned readers, fresh-versus-warm graphs and retained-source revocation. Nonvacuous initial/surviving observations and separately authored peer/boundary controls are mandatory.

## Impact

- Affected production capability, if baseline warrants it: `cg_core::ReadView`, bounded metadata projection and existing local graph/navigation APIs; optional small explicitly reviewed CLI transport only if a real user-facing operation lacks one. No new dependency and no provider SDK.
- Affected verification: source-pinned local oracle driver, candidate CLI/SDK transport, typed source identity comparator and source-derived receipt; OpenSpec graph-storage, graph-semantics and quality-parity deltas.
- Whole-body historical paired denominator stays unchanged. The fourteen source IDs are a **planning selection only**. Independent review determines per-obligation source-projection evidence; original gated provider bodies remain unexecuted unless their real original conditions are satisfied. Three other declarations (296/422/429) remain provider/implementation-coupled, not silently counted.
