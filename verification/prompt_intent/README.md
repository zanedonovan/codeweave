# Opt-in prompt context

`original.py UPSTREAM CODEWEAVE PROBE REPORT` selects 27 unchanged test bodies (22 multilingual keyword/code-token cases and five graph-vocabulary behavior cases). Build the probe using `cargo build --locked -p cg-core --example prompt_intent`. The real Rust library classifies prompts. For the graph cases the adapter indexes the exact original checked-in fixture through the real CLI and delegates the bounded metadata query to that library. The adapter does not recreate matching behavior or render an MCP response.

`public.py CODEWEAVE REPORT [--prior PREVIOUS_CODEWEAVE]` invokes the actual stdin hook against isolated graphs. It checks revision, line, file and kind against the default MCP server under explicit and absent retention; it also checks no source/dirty-checkout disclosure, sibling-only declarations, events, byte limits and no archive mutation. With a prior binary it verifies reversal of a historical singleton false positive. This is not a Claude/Pi plugin-install or auto-hook test.

`mutate.py CHECKOUT SOURCE_SHA REPORT` compiles three selected faults separately after a green baseline in an independent temporary target. These controls do not certify every possible fault or release.

The remaining seven upstream private vocabulary-maintenance tests (including vendor-driven healing) and eleven automatic project-discovery tests are **not included**. Reads here do not rebuild postings or open a checkout based on an untrusted event.
