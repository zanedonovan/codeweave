## Decisions

Normalize slash/backslash separators and dot components, accept root aliases (including an actual empty prefix); reject parent components, control bytes, drive paths and UNC/device paths. A single leading slash denotes the index root, not the host root. Use parameterized exact-or-component-boundary prefix SQL within one selected repository. These rules do not relax inputs to other tools.

For multiple exact graph definitions, return separate groups anchored by (repository, node ID); do not flatten neighbors of different roots. Budget roots, total node visits/results and edges using the existing bounded BFS budget and advertise truncation. Preserve current static evidence and type labels, even if a real cross-project reference exists: equal names alone are not new edges. An explicit file filter that matched no root returns an honest empty result rather than the original fallback to unrestricted definitions.

## Verification

Run the exact 13 path assertions on the reference and the native executable's real MCP endpoint. Exercise default and non-default allowed lists, lexical escapes, sibling path prefixes and another database/repository with harmless fixtures. Compare the six original same-name cases without altering their Markdown expectations; separately require file/ID and directed-edge evidence on JSON CLI and MCP. A broken or ungrounded graph relation is a gap, not a reason to synthesize navigation. No token benchmark.
