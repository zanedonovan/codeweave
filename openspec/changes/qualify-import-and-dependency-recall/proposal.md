## Why
A source import spelling, symbol binding, persisted file dependency and runtime call are different observations. Existing parser snapshots do not exercise consumers of those persisted facts. A C++ macro guard also rejects a valid, compiler-checked free function while correctly refusing an unrelated invalid cv-qualified form.
## What Changes
Replay 53 unchanged source and graph cases, distinguish ambiguous Python roots and implicit Go satisfaction from explicit source edges, and narrowly restore eligible C++ free inline declaration spelling. Require source-grounded counterexamples; do not make a bare name or package suffix sufficient.
## Impact
Offline Rust extraction/indexing and verification. No compiler execution during indexing, new cloud dependency, or runtime dispatch claim.
