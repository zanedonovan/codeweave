## Context

The kernel already emits a flagged implements reference for a bare Ruby mixin call, and the dependency module already proves literal require-relative operands within admitted source paths.

## Decisions

1. Reuse the same captured normal admitted source snapshot and direct literal loader evidence. No new filesystem reads, transitive loading, bare require path or physical race/absence guarantee.
2. Bound source size/unit count/census and per-unit load/site count. Only ordinary admitted .rb files, direct loader prefix, simple top-level class and ordinary directly loaded pure top-level module declarations qualify. Site and declaration must match exact native graph anchors.
3. Require unique admitted case-folded file paths, exact provider identity and globally unambiguous admitted short class/module/constant names. Withhold on loader or mixin shadowing, relevant dynamic mutation, invalid syntax, uncertain shape, covered participant, missing/ambiguous provider or incomplete bounded evidence.
4. Emit heuristic implements source relations with basis ruby-explicit-local-mixin, operation mixinKind and runtimeVerified false. Persist the existing graph kind, coordinates and heuristic provenance; the public graph API does not expose arbitrary source-relation metadata. These are source-declaration navigation only, not runtime method dispatch, linearization, availability or load-order claims. Keep existing import and unrelated edges unchanged.
5. Advance native derivation .80 to .81; warm indexing must retract and retarget edges like a fresh index.

## Validation

Use authored, unchanged literal provider and explicit loader fixtures for the three operations; compare the old actual ordinary CLI with the new actual candidate. Keep the historical original extraction rows for absent or bare require authority unchanged without credit.
