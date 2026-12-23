# Corpus admission and census

The pinned SpannerCG suites contain 24 selected original declarations (93 static `expect(...)` sites). One is an eight-row `it.each`, so the unchanged Vitest runs execute **31 invocations**, not 31 distinct source sites. All 24 were previously unlinked on 8ec7594. Reference **31/31**, Rust **24/31** (17 of 24 complete source bodies); see [the per-invocation results](candidate.json). The same native executable produced [the Linux controls](controls.json).

- `generated-detection`: 4/4; `include-config` scope: 2/2; `extension-mapping` classification: 3/3.
- `census`: 4/8. Native identifies a Java `FooTest` as a test; the reference classifier calls it code (#28). Native census does not claim per-language compiler-producer guidance (#44). Its scan rightly does not count files already excluded by configuration, unlike the supplied pre-classified list passed to the reference report builder (#54). Its actual output is JSON rather than the reference clean-corpus text (#88).
- `foundation` state directory: 11/14 runtime checks. Three remain red (#468, #500, #513). No ambient `SPANNERCG_DIR` archive relocation, and the native basename is not the reference basename. Eight invalid override rows agree on a default path: **this is not evidence that native implements the override**.

`inspect_census` exercises native SDK path operations; `census`, `scope`, `project-config`, `setup` and `index` use the actual CLI. The report-builder adapter writes only the original fixture paths into a temporary directory, scans with the real policy and exposes the real values. The pure preview adapter passes supplied logical paths to the same native bounded projection used by the CLI. This does not claim a JS-callback-compatible API, byte-identical formatting, or native loading of SpannerCG's JavaScript.

[Paired operational evidence](before-control.json) is separate. The frozen .63 CLI indexed both planted reserved-dir files and counted no generated Go source; the candidate kept only the ordinary similarly named user directory and counted the nested Go mock. SQL retained both same-name declarations and ranked the handwritten one first. The additional exclude changed a proposed 6 to 5 but made no edit. After a denied linked config, the old pinned reader remained unchanged; after repair a second fresh archive equalled the warm graph. A real long-interval watcher observed ordinary source changes and the explicit config invalidation. The tests do not claim that a silent absence of events proves an OS backend never sent an event.

```sh
cargo build --locked -p spannercg --bin codeweave
cargo build --locked -p cg-indexer --example inspect_census
python3 verification/corpus22/run.py --upstream ../upstream --cli target/debug/codeweave --probe target/debug/examples/inspect_census --out /tmp/paired.json
python3 verification/corpus22/controls.py --cli target/debug/codeweave --out /tmp/control.json
```
