# Nested extraction and graph tests

Both profiles run original Vitest bodies from [the pinned upstream revision](https://github.com/cloudspannerecosystem/spannercg/tree/0be8aa41994daa80a3f2262bed4c6ff12dc4494b), including their setup and cleanup, against the reference and the named Rust artifact. Each selected body must execute an assertion; otherwise a conditional early return could look green.

| Distinct profile | Reference / Rust at native product `1d543ae` | What it observes |
|---|---|---|
| [Source-local extraction](extract-baseline.json) | 116/116 and 116/116 | Original source strings and actual Rust `detect_language`/`extract_raw`: Vue/Astro, typed constructor and decorator references, COBOL, VB.NET, Delphi forms, Erlang and Pascal. 313 static expectation locations. No graph publication or resolution. |
| [Graph integration](graph-baseline.json) | 5/5 and 5/5 | Original TypeScript project, real Codeweave `index`, `callers`, `callees` and `impact`. Test setup gets node IDs from read-only rows in the published SQLite archive. 11 static expectation locations. |

**What five green graph cases do not prove:** two only require an array for callers/callees; they do not prove a specific call is present. One checks the construction of `DerivedClass` appears in both directions. The impact tests check root inclusion and that a leaf method does not pull in its containing class. In the [sensitivity control](controls.json), deleting traversal results and incorrectly adding a genuine containing parent made only those last two semantic regressions (#774 and #536) fail: 3/5 still green. Removing constructor/decorator references made 7/116 source cases fail. These are perturbations of returned data, **not** source mutation scores.

Full selected groups, limits and implementation contract: [active design](../../openspec/changes/expand-nested-extractor-and-graph-bodies/design.md). A boolean language-support observation comes from actually invoking that language's extractor on an empty source, not a copied allowlist. No equivalence to a broad registry enumeration is claimed. Native diagnostics are not converted to fabricated successes; the selected Pascal case checks their count.

```sh
cargo build --locked --bin codeweave
cargo build --locked -p cg-extract --example portable_body_probe
python3 verification/extended_bodies/run_phase8.py --upstream ../upstream \
  --profile extract --binary target/debug/examples/portable_body_probe --out /tmp/extended-extract.json --strict
python3 verification/extended_bodies/run_phase8.py --upstream ../upstream \
  --profile graph --binary target/debug/codeweave --out /tmp/extended-graph.json --strict
python3 verification/extended_bodies/control.py --upstream ../upstream \
  --probe target/debug/examples/portable_body_probe --cli target/debug/codeweave --out /tmp/extended-controls.json
```
