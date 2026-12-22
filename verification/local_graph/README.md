# Repository-local graph evidence

The six `local_graph_observations` tests in
[the core contract](../../crates/core/tests/support/local_graph_contract.rs)
exercise real SQLite publications/read views. They are additional native controls,
not unchanged upstream tests:

- Typed site counts, containment, named imports, non-export classification, distinct directed file neighbors and a three-file cycle.
- Pinned old reader, new revision, same symbol duplicated in another repo, and valid same-repo SCIP links used consistently by the file inspector and affected API.
- Containment cycles and conflicting parents fail without returning an invented depth.
- Oversize fact rows, malformed facts and a legacy config field fail closed; retained text is never fetched (35 MB stored for the control).
- A repeated long label exceeds the fixed encoded response budget; a short metrics projection on the same graph succeeds.
- 130 independent file cycles produce 128 genuine witnesses and a truncation flag; unrecognized provenance cannot inject free-form text into public navigation.

[Three selected mutants](selected-mutations.json) record the exact original
source digest and single replacement. Independently compiled temporary copies
of `cg-core` ran the named test once before and once after each replacement.
All three controls passed, all three mutants failed a runtime assertion (101).
None was a compile failure. To repeat, apply each substitution individually
and run `cargo test -p cg-core --test navigation_contract <affected_test> -- --exact`.

The [complete graph-body runner](../graph_bodies/run.py) separately exercises
32 original tests: 25 using a four-file TypeScript fixture and 7 using declared
graph fixtures. Five were measured in an earlier tranche; shape-only assertions
are not proof of correct reachability. This is not a full-project parity or
coverage claim.
