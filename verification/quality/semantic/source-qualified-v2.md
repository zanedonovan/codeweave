# Source-qualified v2 receipt reducer

The v1 source-truth and raw inclusion gates are unchanged. This optional diagnostic reduces independently collected receipts for the same native executable and 81 pinned reference fixtures, with two narrow additional adjudications:

- A declared Java interface implementation can be present as one `possible-virtual` source relation without being an ordinary invocation.
- An exact bound-invalid Spring event listener can remain absent from the literal graph when an authenticated Java/Spring compile proves the bound violation, the three annotation listeners remain, and a separately corrected subtype produces the fourth relation.

Neither case changes the raw inclusion denominator, graph edge kind, v1 result, release eligibility, or measured runtime behavior. The output retains the entire v1 decision and exposes `source_qualified_v2_pass` separately, with zero new raw credit.

## Reduce an existing evidence bundle

The caller must obtain the manifest SHA-256 independently from trusted measurement custody. Do not compute a new hash of arbitrary external input and call that authentication. A digest proves byte identity, not who produced the evidence. The reducer does not execute fixture code, build products, rerun native queries or run the supplied producer scripts. It reads receipts and artifacts, and uses Git read-only object-name plumbing to check source identities and the shared SDK/core closure.

```sh
python -B verification/quality/reduce_source_truth_v2.py \
  --manifest "$MANIFEST" \
  --expected-sha256 "$INDEPENDENT_MANIFEST_SHA256" \
  --out "$NEW_DECISION"
```

The manifest is JSON with schema `source-qualified-v2-receipt-manifest/1`. It contains:

- `receipts`: exactly seven roles `legacy`, `interface`, `event`, `compiler`, `reference_build`, `probe_build`, `ordinary_build`. Each has `directory` and `terminal_sha256`. The directory contains its actual terminal JSON and the named reports, command logs, child receipts and SDK request files identified by that terminal.
- `recorded_inputs`: map historical path identity strings appearing in terminal input pins, build roles or the raw/v1 runner argv to their actual artifact paths in the present bundle. The reducer never opens a recorded path solely because it appeared in a receipt. Each mapped leaf is compared to the digest specified by the authenticated receipt and every map entry must be consumed.
- `observer_producers`: roles `interface` and `event`, each with `driver` and `observer`, paths to the actual historical producer bytes. Their digests are checked against the terminal; they are not executed.
- `reference_roots`: roles `event` and `legacy`, paths to the pinned original source directories (including Git objects, built `dist` and installed `node_modules`). The source Git tree/blob inventory, source and dist digests and complete installed dependency inventory must agree with the authenticated reference build receipt. The event observer may use a separately retained original build only if all actual built bytes agree.
- `product_checkout`: path to a Git object library containing the ordinary and SDK build commits. Both source trees are verified; the core-only SDK probe requires the same `Cargo.toml`, `Cargo.lock` and `crates/core` objects and exact `verification-probes` feature.
- `evaluator_inputs`: map from the logical names returned by `reduce_source_truth_v2.evaluator_paths()` to independently pinned SHA-256 digests of the reducer's v1/v2 dependencies and historical control inputs. The reducer verifies the actual imported module paths, not copies named by the manifest.

Relative artifact paths are interpreted under the manifest directory and may be relocated together unchanged. A manifest can also explicitly name absolute artifact paths, but then changing those paths requires a new independently approved manifest digest. Recorded identity keys are historical strings and need not be paths on this machine. Linked or noncanonical relative inventory components, duplicate JSON keys, missing or extra roles and tampered digest-bound input all fail closed. No result file is overwritten.

An exit code of zero means that the supplementary qualification passed for this supplied receipt bundle only. Inspect the raw and legacy fields independently. Failure of the reducer is not evidence that the underlying product failed a native test: identity, custody or schema may have been incomplete.

## Tests

```sh
python -B -m unittest discover -s verification/quality -p 'test_observe_source_truth_v2.py'
python -B -m unittest discover -s verification/quality -p 'test_reduce_source_truth_v2.py'
```

The synthetic parser and custody tests do not represent actual native observations. To run the additional pure mutations and actual-receipt join tests, supply the independently collected manifest:

```sh
SOURCE_TRUTH_V2_MANIFEST="$MANIFEST" \
SOURCE_TRUTH_V2_MANIFEST_SHA256="$INDEPENDENT_MANIFEST_SHA256" \
python -B -m unittest discover -s verification/quality -p 'test_reduce_source_truth_v2.py'
```

These external-receipt tests are explicitly skipped without the manifest. They add no product execution or coverage credit. Unknown source losses or changed unaffected controls must still fail; both original raw/v1 outcomes remain recorded.

## Separate measurement integration

The reducer is not a release workflow. A later owned hosted runner may construct the manifest from its own actual product/reference build outputs, the unchanged raw81 and v1 runs (including their nonzero exits), real compile-only Spring controls, and the two native observers. It must use one independently pinned subject, owned process execution with subprocess drain and resource limits, a fixed-input SDK stdin transport, full source/build hash fences, and separate raw/legacy/typed outputs. Bind the actual artifact digests after execution; never insert expected fixture answers in place of observed ones. Keep measurement and receipt reduction separate, and do not alter any release, coverage or token benchmark gate.
