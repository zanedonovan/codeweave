## Implementation
- [x] Implement local version/help, plain-output and no-watch contracts (reviewed source `b5cf374`).
## Verification
- [x] Replay 19 original test declarations (35 runtime cases), preserving each observed child exit/response (`verification/cli_entrypoints/original-observed.json`: 35/35 reference, 6/35 native).
- [x] Verify explicit archive selection, machine output and ordered MCP startup with isolated profiles; record selected mutation controls and independent review. No release/parity claim from this slice. See `verification/cli_entrypoints/{public-observed,mutations}.json` and its README.
