# Optional upstream native-kernel contract

The fixed reference is SpannerCG commit `0be8aa41994daa80a3f2262bed4c6ff12dc4494b`. This cohort is **not** a new block of 31 successful upstream comparisons.

| Observation | Result | What was actually exercised |
|---|---:|---|
| Unchanged TS/JS, C/C++, Ruby upstream Vitest suites | 31 skipped, 0 assertions | The original locked Rust addon did not compile. There are 14 E0433 diagnostics in 13 source files; no genuine pinned addon loaded. |
| Quarantined import-only diagnostic | 31/31, 141 assertions | Exactly those 14 unqualified `env::var` fallbacks changed to `std::env::var`. Patch, lock, 73 dependency checksums, upstream tree, compiler diagnostics and binary are attested. This is a modified reference, not parity credit. |
| Replayed assertions calling the public Rust extraction API against real upstream WASM | 4/31 on both revisions | A Ruby reference-origin assertion went green; an assertion expecting C++ extraction to return null now fails because the port recognizes a compiler-valid expression. Per-row losses are retained. |
| Additional complete graph-fact comparison | 24/31 → 28/31 with two specified storage defaults; raw 0/31 on both | Not 28 entire Vitest bodies. Only absent tree-sitter edge provenance and absent/empty reference candidates are normalized in this projection. No source ranges or other disagreements are discarded. The three remaining supplemental mismatches are the malformed C, TypeScript, and Ruby inputs. |
| Independent signed 260-case historical WASM field projection | 245/260 → 246/260 | All seven fresh WASM shard contents matched. One real C++ refusal disappeared; other 14 signed multiset differences stayed identical. This historical six-field reference projection does not inspect the newly preserved origin field. |

The upstream suite has 21 test declarations (including three literal parameter tables expanding to 5, 5 and 3 runtime cases). The 12 directly declared assertion sites and 15 shared-helper assertion sites are not 27 independent runtime cases. The three suites' output is intentionally not added to the unconditional full-body ledger.

**Observable product changes** (source checkpoint `8319f98053877abd0c7a7191d61ea7b7ab6154da`):

- ABI v2's explicit source-origin bit now survives Rust decoding as optional reference `filePath`. The value comes only from the file already being extracted. It is not a target path, permission, or reason to resolve a project symbol. Ordinary calls continue to omit it, and older serialized records still load.
- A spaced, niladic, explicit C++ member dereference such as `it.operator *()` is captured at its original UTF-16 position when the existing whole-tree certificate succeeds. Unrelated syntax errors, a nonempty argument list, and unsupported spellings abstain. A syntax-only GCC control and the public CLI cover the original expression; neither invokes the source nor claims a runtime dispatch target.

## Replay

From the repository root, set `UP` to a clean full checkout of the exact upstream pin with its locked Node dependencies and built JS distribution. Set `OLD_CLI` and `OLD_PROBE` to the immutable .66 executables, `CLI` and `PROBE` to candidate executables (`codeweave` and `cg-extract --example c_family_probe`), and `QA` to a writable temporary directory. Node, Python 3.11+, Rust, C/C++ toolchains and the lock's registry archives are required. The pristine source and patch are built in isolated temp directories. No addon is put in Codeweave or the upstream checkout.

```sh
python verification/kernel24/build_oracle.py "$UP" "$QA/diagnostic"
D="$QA/diagnostic"
python verification/kernel24/run.py "$UP" "$OLD_PROBE" "$D/patched-diagnostic.node" "$D/build-issues.json" "$D/import-only.patch" "$QA/before.json" "$D/attestation.json"
python verification/kernel24/run.py "$UP" "$PROBE" "$D/patched-diagnostic.node" "$D/build-issues.json" "$D/import-only.patch" "$QA/after.json" "$D/attestation.json"
python verification/kernel24/controls.py "$UP" "$OLD_CLI" "$OLD_PROBE" "$QA/old-public.json" --legacy
python verification/kernel24/controls.py "$UP" "$CLI" "$PROBE" "$QA/new-public.json"
node crates/extract/tools/vitest-extraction-corpus.cjs "$UP" "$QA/fresh260"
python verification/kernel24/raw260.py "$QA/fresh260" "$OLD_PROBE" "$PROBE" "$QA/signed260.json"
python verification/kernel24/mutate.py "$QA/mutations.json"
```

The public controls include full indexing, no-op sync, changed/renamed/restored Ruby source, fresh-versus-warm checks and rollback after invalid C++. The two compiled mutants use the actual production certificate and locked native grammar in isolated disposable crates; this samples two guards and is not a project-wide mutation score. Rebuilds can have different ELF hashes; attestations bind each individual run.
