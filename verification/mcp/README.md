# MCP verification

Requires the pinned Rust dependencies, `llvm-tools-preview` for LLVM reports, and local TCP. Run in an isolated checkout with enough temporary disk space. Read-only work is separated by physical graph files, not SQL-level tenancy.

```sh
python3 verification/mcp/coverage.py --root . --target /tmp/cw-coverage-target \
  --revision HEAD --output /tmp/coverage.json --misses /tmp/coverage-gaps.json
python3 verification/mcp/mutate.py --root . --target /tmp/cw-mutation-target --output /tmp/mutants.json
```

[Measured coverage at 5fa7233](coverage-5fa7233.json) (and [previous measurement](coverage-924d76f.json)) covers all CLI tests plus a two-process stdio↔HTTP bridge over JSON and SSE. The report lists all compiled CLI source, including test code inside production modules; the four-adapter subtotal excludes the external SDK code and does not stand for workspace coverage. [Three isolated mutations](mutations-924d76f.json) verify inclusive incoming/outgoing limits and call-by-name authorization. Each focused test passed unmodified and failed after its mutation; the broader independent workspace mutation suite is separate.

The [explore probe](explore_probe.py) uses the original built `dist/bin/codegraph.js` at its pinned Git revision, and exports identical tracked TypeScript files into two separate scratch checkouts. Run with `--scope graph-and-db` and `--scope local-query`. On the new binary use `--expect-budget` to check the advertised ceiling, exact source-byte accounting and graph closure rather than accepting a stale binary.

The Explore probe preserves its original set/byte metrics and also reports ordered `(repo, path)` groups, ordered groups with source, and expected-marker ownership within the expected file. The focused paired fixture checks implementation-source selection without conflating test caller witnesses with displayed test source:

```sh
python3 -m unittest discover -s verification/mcp -p test_explore_probe.py
python3 verification/mcp/checkout_flow_groups.py --upstream /path/to/pinned-spannercg \
  --binary /path/to/codeweave --output /tmp/checkout-flow-groups.json --require-parity
```
