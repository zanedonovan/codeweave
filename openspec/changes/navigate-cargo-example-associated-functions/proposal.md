## Why
Two genuine calls in an unchanged public Cargo example are extracted but not reachable. SpannerCG also points a different call to the wrong destructor.
## What Changes
Support bounded discovery of example targets and navigation from explicit source-bound Rust types to ordinary inherent associated functions; preserve ambiguity and compiler-ownership vetoes.
## Capabilities
- Modified: graph-semantics
## Impact
Local Rust resolver, revision epoch, offline CLI/SDK QA. No build scripts, Cargo subprocesses, or dependency fetching in the indexer.
