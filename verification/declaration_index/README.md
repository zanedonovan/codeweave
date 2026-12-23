# Declaration extraction, shared-header calls and indexing

Pinned upstream: `0be8aa41994daa80a3f2262bed4c6ff12dc4494b`. This lane executes all 48 original test bodies/expectations in five complete `extraction.test.ts` groups, not 48 hand-transcribed examples. The runner records source identity, actual assertion statuses, tool inputs and executable hashes. Of the 48, 28 had no prior paired evidence; the other 20 already contributed to a raw-tuple suite and are not new raw samples.

- Observed: original **48/48**, frozen .58 **45/48**, corrected Rust **46/48**. Scala cross-file dependencies is the only changed body; the two fresh selective starts still fail before assertions. The independent 260-case raw tuple ledger is unchanged (**245 exact**, 14 parse refusals and one Metal metadata disagreement).
- 38 source cases: ArkTS (16), Scala (22). The SDK probe calls real linked extraction/language inventory. No HarmonyOS runtime or Apple SDK is involved.
- 10 project cases: Scala trait dependencies, renamed TypeScript default import, eight full/index/sync operations. The transport maps native publication counts and real SQLite file rows, actual changes/sync and impact. Two fresh selective starts (`6806`, `6837`) receive “full sync required: graph database does not exist”. They remain red: substituting a complete index would hide a missing operation.
- C++ navigation is a separate corrected-source experiment, not a new original test. Both the caller and the implementation must quote-include the same adjacent header; the duplicate/opaque/overloaded/SCIP/conditional cases intentionally abstain. The frontend recognizes direct `std::string` return declarations in bounded .h inputs only when the complete C++ parse succeeds and the C parse fails. This is not a build-graph resolver or a linker.
- Scala support recognizes a generic type head on an explicit annotation/trait extension with a single eligible declaration in the same declared package and directory. A same-FQN duplicate elsewhere in the checkout vetoes the link. Compiler coverage, imports and local shadows veto heuristics. It does not perform implicit search or infer runtime calls.
- `controls.py` compiles the four unchanged Scala files with scalac 2.13.16, and compiles/links the corrected C++ .h and .hpp fixtures with g++17. It never executes the resulting classfiles/shared object. It verifies database edges, UTF-16 columns, warm sync, stale edge removal and duplicate restoration directly. The original C++ user source without a declaration remains unbound; removing the include from the implementation still links in this simple build but no longer meets the static rule.
- The previous phase's generated Metal/CUDA and sibling header controls remain separately runnable unchanged in substance; pass `--legacy-dot-h` to `verification/native_dialects/controls.py` only with the frozen .58 analyzer that demonstrably refused that header. The new lane explicitly expects the same .h to publish. Neither treats a changed diagnostic as raw oracle agreement.

Reproduce from the workspace with the previous verified upstream checkout and Scala jars available:

```sh
cargo build --offline --locked -p spannercg --bin codeweave
cargo build --offline --locked -p cg-extract --example c_family_probe
cargo build --offline --locked -p cg-core --features verification-probes --example graph_query_probe
python3 verification/declaration_index/run.py ../upstream target/debug/codeweave target/debug/examples/c_family_probe target/debug/examples/graph_query_probe /tmp/bodies.json
python3 verification/declaration_index/controls.py target/debug/codeweave ../upstream ../verification-work/scala-jars /tmp/compiler.json
```
