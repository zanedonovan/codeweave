## Why

The ArkTS extractor already preserves ordinary methods and ArkUI page structs, but the explicit literal `router.pushUrl` in the standard source layout does not expose a page-source target. A source-navigation relationship is useful without claiming a deployed route or treating the router call as a call to the page struct.

## What changes

- Add a bounded, heuristic `possible_page_source_target` relation between an exact ordinary router call's owning method and one directly declared `@Entry @Component` struct at the literal same-module source path.
- Keep runtime and registration verification false; require an alias-free, held source-only profile, abstain on uncertain authority, and retain ordinary call/reference semantics and counters.
- Recompute the full derived relation on warm indexing, with a derivation epoch advance and exact native controls. Original raw parity is a separate actual replay gate.

## Capabilities

- `graph-semantics`: add a narrow ArkUI page-source hint. No new public endpoint, SDK dependency, database schema, deployment manifest interpretation or routing simulator.
