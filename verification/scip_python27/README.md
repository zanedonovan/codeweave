# Exact Python SCIP source evidence

The actual synthetic fixture under fixture/ was indexed offline by official
@sourcegraph/scip-python 0.6.8. The package integrity, lock digest, source
hashes, actual emitted artifacts and controlled literal Python result are in
artifacts/compiler.json. No private installation inventory is part of the
receipt.

The altered artifact is **not** producer output: official SCIP protobuf
bindings shift only the genuine settle_invoice definition to an actual same
symbol recursive use. Original source and all other decoded producer fields
are unchanged. Actual scip-python reports the entire parenthesized bare
identifier range and the terminal member identifier for a parenthesized
member call. Its unspecified position encoding correctly abstains on the
astral source row rather than guessing.

Run with the locked native CLI and inspect_scip example, pinned upstream,
and locally regenerated synthetic artifacts. The exact historical protobuf artifacts are retained privately because the producer embeds a local checkout URI. The checked-in compiler receipt records their original hashes; regeneration under another checkout produces its own receipt.

~~~sh
cargo build --locked --offline -p cg-indexer --example scip_inspect
cargo build --locked --offline --bin codeweave
python3 verification/scip19/run.py ../upstream target/debug/examples/scip_inspect target/debug/codeweave raw24.json
python3 verification/scip_python27/repeat.py ../upstream verification/quality/3f9f53f/p19-scip.json raw24.json fixed13.json
python3 verification/scip_python27/public.py /path/to/previous-dot69-codeweave target/debug/codeweave /new/output public.json
python3 verification/scip_python27/mutate.py . EXACT_JOINT_PRODUCT_COMMIT target mutations.json
~~~

The optional pre-epoch --stage only qualifies fresh controls, not migration.
Final public replay omits it. The fixed prior 13/50 subset and complete
historical 24-body comparison preserve literal original assertions and add
zero source cases to the prior parity denominator. Compiler-backed source
controls are separate; an indexed call is not runtime execution proof.

To reproduce the artifacts, install the exact package version with
lifecycle scripts disabled in a separate scratch directory, and use the same
official protobuf dependencies as verification/scip19. The generator verifies
the recorded package integrity and version and only runs on the controlled
synthetic source. It uses a disposable synthetic root. The emitted protobuf metadata can still contain that checkout URI, so keep generated binary artifacts local and publish only their original digests.

~~~sh
python3 verification/scip_python27/produce.py /path/to/pinned-scip-python-sdk /path/to/scip19-deps /new/output
~~~

The source/test scope passed independent read-only review and actual grouped
73/73 indexer library tests including the three focused Python tests; the
additional duplicate-ID coordinate assertion passed a separate exact named
warm test. Durable preflight receipts do not substitute for the final
immutable product or selected compiling mutation replay.

## Final immutable owner replay

Product `8a76e8fd5ec0ea018b90284bb12c0790a402f70c`. Actual locked CLI
`f0749c3d0eed81a5e2c008cc7e31d1c9bc8fac0bc3912ddb24ebbe9fec2d5353`.
The original 24 selected bodies passed in the unchanged reference lane;
13 of 24 native passed, with all prior differences preserved. The fixed
13-body, 50-expect subset remains 6/13. None of these are new declaration
sites. The separate authentic compiler/altered artifact controls passed
20/20 including actual same-source epoch migration; a valid parenthesized
member use was repaired and the altered recursive definition refused.

Actual selected compiling faults both failed the intended test after their
named baseline passed. The first run failed writing its final report due to
a string/Path conversion at the verifier's own digest; it receives no credit
and its separate rejection is retained. The corrected receipt measures a
complete second run over the same immutable product and two exact faults.
