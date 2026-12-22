# Whole upstream bodies: local extraction

[Paired receipt](phase7.json): **130/130** original TypeScript, **130/130** Codeweave Rust library. These are actual original test bodies, not searches for anticipated names in test files. The 130 cases cover 24 language-detection cases; 89 source extraction cases (including export flags, locations, containment, references and language-specific syntax); and all 17 MyBatis/iBatis cases. Twenty complete describe blocks are declared in advance. The manifest has 348 static `expect(...)` locations; do not report 348 runtime assertions.

For each selected case the driver copies the unmodified test files from the pinned upstream commit, verifies exact full Vitest titles against their TypeScript syntax tree and records both outcomes. The native side calls `cg_extract::detect_language`/`extract_raw` on the supplied path label and source. The bridge exposes the actual rows and references to Vitest; native grammars are statically linked. This is a Rust **library** measurement, not evidence about the search CLI, persistence, framework dispatch, permissions or production latency. Prior golden-fixture cases may overlap: count original source declarations only once.

```sh
cargo build --locked -p cg-extract --example portable_body_probe
python3 verification/extraction_bodies/run_extraction.py \
  --upstream ../upstream --probe target/debug/examples/portable_body_probe \
  --out /tmp/paired-extraction.json --strict
python3 verification/extraction_bodies/counterfactual.py \
  --upstream ../upstream --probe target/debug/examples/portable_body_probe \
  --out /tmp/extraction-transport-control.json
```

Use a clean upstream checkout at `0be8aa41994daa80a3f2262bed4c6ff12dc4494b` with its pinned Node dependencies present. The driver does not install dependencies. [Sensitivity control](transport-control.json): deliberately changing returned Go language labels and removing XML method nodes makes 14 unchanged cases fail (116/130 native vs 130/130 reference; strict mode exits nonzero). This demonstrates that Vitest consumed native output, not broad source-mutation coverage. The reference baseline and native candidate are in one report; no earlier Rust probe was retroactively assumed to pass.
