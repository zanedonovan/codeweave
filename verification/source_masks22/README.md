# Source masks and local theme sections

The replay selects 27 original declarations at pinned upstream commit
`0be8aa41994daa80a3f2262bed4c6ff12dc4494b`. The two fixture loops expand
to 22 names apiece. There are 57 syntactic assertions and 69 distinct Vitest
invocations, not 69 new test declarations. The 500-input seeded comparison is
one of those invocations. The two optional N-API-only declarations are not run.

| Subject | Prior .63 | Candidate |
|---|---:|---:|
| Original masking bodies | 23/63 | 63/63 |
| Liquid import bodies | 2/5 | 5/5 |
| Shopify file dependency via a published index | 0/1 | 1/1 |

In .63 the actual C scanner answered 23 comparisons. Forty other masking
cases were not available via the requisite language-specific projection;
they are not forty repaired syntax bugs. The other four differences were
observed existing operations (three missing source signatures, one missing
local section dependency). All 69 selected original bodies pass on the
reference. An Oracle worker calls the real Rust API over a framed local
pipe; it does not load an N-API library or reproduce the algorithm in JS.

Run with a separately built original checkout and locked Rust toolchain:

    cargo build --offline --locked --bin codeweave
    cargo build --offline --locked -p cg-extract --example c_family_probe --example source_mask
    cargo build --offline --locked -p cg-core --example graph_query_probe
    python verification/source_masks22/run.py ../upstream target/debug/codeweave target/debug/examples/c_family_probe target/debug/examples/graph_query_probe /tmp/result.json --mask target/debug/examples/source_mask
    python verification/source_masks22/controls.py target/debug/codeweave /tmp/controls.json
    python verification/source_masks22/mutate.py /tmp/mutants.json

To replay the .63 control, pass binaries from that revision and use
`--baseline` instead of `--mask`. This compiles the original immutable C
scanner, not a reconstruction of its unavailable multi-language API. The
read-only graph-query transport used in these receipts is the unchanged
.63 one; its executable and source hashes are included.

The authored CLI/SQLite check separately establishes a C table call that
was hidden by the historical lexical scan after a quoted character. Changing
the initializer changes the target. GCC checks syntax only; no fixture runs.
A template in theme A links to its own section at a checked UTF-16 position,
not a same-named sibling in B. Duplicate, malformed, missing and path-like
inputs retract the dependency. Store reuse equals a fresh index after each
edit; restoration equals the original. Source or target covered by SCIP
suppresses the heuristic. A repeated genuine type is a single dependency
anchored at its earliest occurrence. A regression observed during development
was corrected in the product and the original template-oracle test was left
unchanged.

The lexical C/JS API deliberately agrees with the legacy fragment behavior
(including C single quotes). It is **not** a compiler. Actual C dispatch uses
the parsed tree and original UTF-8 byte ranges; its scan only supplies
candidates for subsequent symbol/receiver checks. Byte and UTF-16 masks have
separate coordinate contracts. Site/trivia interpretation on malformed input
may be incomplete. Three selected mutations exercise coordinate width,
line-feed retention and exclusion of ambiguous theme roots; this is not a
workspace mutation score.
