# Qualify 335 selected unchanged test bodies

The strict candidate workflow has an independent `whole-bodies` job. This is not the 81 source-relationship project check. Test bodies, source byte digests, selectors and adapter/toolchain identities are bound before the measurements are interpreted. A missing source, duplicate or omitted body, zero assertions, a refused index, a missing compiler or a failed suite cannot silently turn green. Upstream is fixed to [0be8aa4](https://github.com/cloudspannerecosystem/spannercg/tree/0be8aa41994daa80a3f2262bed4c6ff12dc4494b).

| Actual subject | Original bodies, both original and Rust roles |
|---|---|
| Actual verified release archive's Linux x86_64 CLI | 14 corpus/file-selection + 5 graph-query + 70 resolution |
| Separately built extraction-library example | 130 original extraction + 116 additional extraction |

In CI the package job first validates all four archives, physical executable headers and SHA256SUMS. The new job independently verifies the same set, extracts the Linux CLI, and reopens its archive to check the member is byte-identical to the executable under test. The library probe is not part of the archive: it is built with Cargo `--release --locked` in a fresh directory, from the exact candidate's cg-extract source, using the same Rust toolchain as the candidate. A successful Cargo build record, example source, crate tree IDs, Cargo.lock, runner/adapter hashes and both executable digests are recorded. The [scope inventory](inventory.json) fixes all full-case identities and original file hashes, not just totals.

**Raw and adjudicated are separate.** Each of the 70 runs against unchanged pinned code; its raw status and failure site are retained. The [three individual controls](individual.json) concern just these source assertions:

- C# lines 3768 and 3786 assume a caller in a different type may call members that are private by default. Compile the exact literal as a library: it must fail at the factory. Exposing only the factory must instead fail at the member; exposing both must compile and expose precisely the intended call target; removing that call must leave no edge. The independent Aaa decoy in the first case must remain untouched. Re-run the actual original Vitest body with only its source literal repaired and every assertion unchanged.
- Go line 4055 treats a multi-result expression as a single-value receiver. The Go compiler must reject exactly that expression; explicitly unpacking and checking the error must compile and navigate the real receiver; retaining the tuple unpack but removing the call must not navigate it. Again replay the corrected source with the original assertions.

Every case uses the same compiler identity across all its variants, the same candidate CLI for real indexing and root-bound public callers/callees, and exact persisted declaration/edge identities. Compiler boundary evidence uses Go and either Roslyn or Mono; C# builds are libraries, not executables. No code from these fixtures is run as an application. Vitest source attribution includes file, line, column, failure count, message, phase and full test identity. Reintroducing an invalid raw edge, replacing the particular failure with a different one, or losing a repair fails. The versionless Scala line 4157 is **not** admitted by this policy: the literal is valid in Scala 3 but not in Scala 2; accepting a different case-class spelling is not evidence that the versioned valid original is handled.

For local engineering work only:
```sh
python3 -B verification/quality/run_whole_bodies.py --diagnostic \
  --candidate "$PWD" --commit "$(git rev-parse HEAD)" --upstream ../upstream \
  --binary /abs/path/codeweave --probe /abs/path/portable_body_probe --out /tmp/NEW-body-evidence
```
Use a clean compiled pinned reference, installed Go and a local C# compiler, a free new output path and stable executable files. Diagnostic mode **never reports a passing release gate**. It reports whether the selected semantics passed, separately. [Historical local diagnostic](working-decision.json) deliberately uses an older unqualified library probe and a working CLI with SHA `408ca2c1…`. Upstream 335/335; local raw 326/335, including 61/70 resolution. Three rows had verified corrected and negative controls; six others still failed. Neither local artifacts nor even a green result on every selected body would establish full upstream parity, all framework behaviors, macOS/Intel/Homebrew readiness, coverage or token savings.

[Earlier failed repairs](8407636-controls.json), [working repairs](working-controls.json), [selected verifier mutations](verifier-mutants.json). No mutation percentage for the product is inferred.
