# Independent checks

The reference is SpannerCG [`0be8aa41`](https://github.com/cloudspannerecosystem/spannercg/tree/0be8aa41994daa80a3f2262bed4c6ff12dc4494b). Test inputs are small public examples or authored fixtures. The product never invokes the reference implementation.

## What was measured

- [Pinned upstream surface](upstream-surface.json): 25 explicit commands, 95 per-command option declarations, two global options, nine MCP tools, 32 grammar mappings, 31 visitor registrations, eight dedicated mixed/file extractors, 27 registered framework resolvers, 36 callback synthesis passes and two ordered Go prepasses. A parser registration or CLI spelling is not evidence that the upstream application behavior is reproduced.
- [15 upstream synthesis suites](framework-matrix-b458fdf.json): 56 literal fixture files, indexed independently. The unmodified reference at its pin produced **47 synthesized edge endpoint pairs** on these examples; Codeweave `b458fdf` matched **0/47**, including after ignoring declaration line ranges. Both named endpoint symbols already existed in the Rust graph in **45/47** cases. This isolates a project-wide resolution gap, not a syntax-support count. Fixtures, source hashes and a missing endpoint example per pass are included; not all original test assertions are rerun.
- [Measured cross-file counterexamples](framework-examples-baseline.json): the reference produced a Sidekiq enqueue-to-worker call, a Celery delay-to-task call, and a Nix option-write-to-declaration reference. At the measured stage Codeweave produced none of these three edges. Matching syntax or a complete-looking file inventory did not recover them. Regenerate on newer commits before treating them as current.
- [Real paired sessions](paired-mcp.json): two local SQLite graphs built from the same Python source. Seven semantic requests return the expected literal, and two inventory requests return nonempty responses on each server. On a 500-file graph, nine opted-in tools are callable in both. The original negotiates 2024-11-05 and emits explanatory text; in the same experiment the SDK port negotiates 2025-11-25 and emits JSON text. Neither identical response formats nor equivalent ranking are claimed.
- [Live service](sdk-live.json): real SDK stdio and authenticated HTTP bridge, missing-token denial, disabled tool, source read after moving the checkout, and 96 reads during 24 alternating publications. Every read returned matching source, symbol and revision. This tests one loopback Linux service, not an enterprise deployment.
- [Independent IaC differential](current-iac.json): on a six-file Nix/Terraform/OpenTofu fixture all 21 natural nodes and 26 edge sites matched; neither infrastructure nor the fixture code ran.
- [Point-in-time 95-call-site triage](../../crates/indexer/verification/call-triage.json): original-only sites are not necessarily missing functionality. At the recorded revision, the author classified 59 contradicted, 25 supported, 5 framework-encoded, 6 unverified. Review sampled all four classes and checked counts. These labels describe these source sites only.

## Coverage and mutations

[First clean baseline](coverage-baseline.json) (`26c6de5`, 59 Rust tests): handwritten Rust covered **4,172/5,075 instrumentable lines** and **930/1,472 LLVM branch outcomes**. The preexisting, upstream-derived Rust kernel was reported separately: **14,804/17,214 lines**, **4,023/6,116 branch outcomes**. [Uncovered positions](baseline-gaps.json) are sorted and deduplicated for authors; do not treat their count as the denominator.

[Baseline mutations](mutation-baseline.json): ten of twelve manually selected behavioral faults were killed. Relaxing the ambiguous incoming SCIP identity and doubling the source size cap both survived. This identified missing assertions, not a 0.83 whole-program mutation score. Later tests explicitly exercise both guards. [Intermediate LLVM measurement](coverage-stage.json) with official SDK and early lifecycle additions at `bcc821a`: 7,659/8,599 first-party lines (89.07%), 1,583/2,300 branch outcomes (68.83%); not a measurement of later source. A compile error, timeout or unmatched mutation location is **not** counted as a kill.

The denominator includes production Rust files and Rust build scripts. Embedded `#[cfg(test)]` modules still appear inside their production files. Test and example files are reported separately. Generated C parser/scanner data, external crate code and non-Rust utilities are outside the Rust instrumentation number. No dead production branches are omitted to make the percentage higher. LLVM branches are not MC/DC or a formal correctness proof. None of these checks measures token savings.

## Reproduce

Use the Rust compiler and matching bundled LLVM tools; tested with rustc 1.100.1, LLVM 23.1.5. The local Cargo cache must already contain the locked dependencies if building offline. Tests use disposable directories and never require a cloud project.

```sh
cargo test --locked --workspace
cargo build --locked -p spannercg --bin codeweave
python3 verification/quality/upstream_surface.py --help
python3 verification/quality/contracts.py target/debug/codeweave --output /tmp/contracts.json
python3 verification/service_smoke.py target/debug/codeweave
python3 verification/quality/paired_mcp.py /path/to/built-pinned-original target/debug/codeweave --adaptive
python3 verification/quality/framework_examples.py /path/to/built-pinned-original target/debug/codeweave
python3 verification/quality/framework_matrix.py /path/to/built-pinned-original --binary target/debug/codeweave --output /tmp/synthesis.json
rustup component add llvm-tools-preview
python3 verification/quality/coverage.py run --root "$PWD" --upstream /path/to/pinned-original \
  --work /absolute/new-test-directory --output /tmp/coverage.json --full-export /tmp/llvm.json
python3 verification/quality/gaps.py /tmp/llvm.json "$PWD" /tmp/gaps.json
python3 verification/quality/mutate.py --root "$PWD" --revision 26c6de5 --suite baseline \
  --work /absolute/new-scratch-clone --output /tmp/mutants.json
```

A sibling disposable clone is mandatory for mutations. History rewrites, a dirty destination and in-place mutation of the real working tree are rejected. Keep outputs generated by a candidate distinct from the original snapshots in [the previous report](../README.md).
