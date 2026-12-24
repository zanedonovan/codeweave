# Source-certified SQL map fragments

This verification lane distinguishes raw extraction facts from graph authority and legacy iBATIS2 from modern MyBatis3. It never executes SQL, constructs a data source, connects to a database, or accesses an external DTD.

- `compiler.py UPSTREAM LEGACY_SDK MYBATIS3_JAR OUT` runs the real official Maven `org.mybatis:mybatis2` 2.5.0 and 2.7.5 artifacts, and the previous authenticated MyBatis 3.5.19 artifact. The published SHA-256/SHA-512 checksums and HTTPS artifact origins are pinned; detached PGP signer verification is not claimed. Source and bundled DTD member digests are recorded. The unchanged historical Account XML has a separate synthetic Java property class for parser validation. 2.5.0 accepts its original DTD in both namespace modes; 2.7.5 blocks the old DTD offline and accepts the corrected official DTD. Only getSql/parser selection is observed, not a deployed mapper.
- `raw.py UPSTREAM CLI PORTABLE_BODY_PROBE PRIOR_FRAMEWORK OUT` repeats the 19 existing whole integration bodies and 17 existing MyBatis robustness source-local bodies. `--current-framework` and `--current-extraction` can consume corresponding independently measured current results without duplicate parity credit.
- `public.py UPSTREAM PREVIOUS_CLI CLI GRAPH_QUERY_PROBE COMPILER_RECEIPT OUT [--stage]` exercises prior false positives and real SQLite/public CLI/SDK publication, source positions and source-free persisted graph, edit/retraction/restore, cold/warm/fresh and compiler-authority controls. `--stage` permits a same-epoch candidate before the joint immutable stamp.

The legacy catalog deliberately admits only a direct literal statement include of a unique earlier fragment in the same document, with both namespace modes agreeing over the entire admitted checkout. Unbound cross-map and nested include contexts, dynamic or duplicate keys, missing source owners, invalid or unsupported source authority, or compiler-covered files abstain. A configuration document's mapper-resource references are not declarations. The strict syntax gate is a bounded XML source profile, not a validating DTD parser or a deployment certificate. Raw extraction remains unchanged.

## Measured final result

Product `623ae873` (native epoch .73):

| Existing measured cohort | Prior | Candidate |
|---|---:|---:|
| Unchanged integration bodies | 14/19 | 15/19 |
| Unchanged raw XML extraction | 17/17 | 17/17 |

Only original #475 improved; #327, #539, #637 and #948 remain unchanged disagreements. The [final raw receipt](observed/final-raw.json) retains all 19 original graph assertions and the 17 raw XML cases. No new parity denominator.

The [final public receipt](observed/final-public.json) measures 34 warm/fresh snapshots, four synthetic compiler-authority transitions and 11 actual prior controls. Seven former false edges (four malformed modern maps and three namespace-less legacy bypasses) disappear. The exact Account include is source-positioned at 5:52; the Unicode/CRLF fixture at 3:20. The old epoch is genuinely republished (three files extracted), then unchanged input is a no-op. The earlier stage deliberately has no migration credit.

[Actual official parser evidence](observed/compiler.json) establishes the historical DTD distinction, mode agreement and genuine XML parser rejection/competing-declaration controls. [Previous raw behavior](observed/previous-raw.json) and [native group commitments](observed/preflight-native.json) preserve the first rejected authored tests and exact test-only correction. The actual four individually compiling parser guard mutations were killed by named assertions with 3/3 baseline tests; [final comparison](observed/final-comparison.json) rebinds the identical parser/lexer source and Rust toolchain, not a new whole-program mutation or runtime deployment measurement.
