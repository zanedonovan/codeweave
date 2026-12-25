## Context

The pinned ArkTS tree-sitter grammar/visitor already publishes struct, property and method anchors with decorator metadata. Use the same admitted clean captured source and exact graph IDs; no filesystem traversal or external provider inference.

## Decisions

1. Limit this profile to one direct ordinary .ets struct with literal @Entry and @Component and no competing same-file annotation bindings or other top-level executable declarations. Require unique direct owned state and method anchors, and one ordinary niladic build. Bound input bytes and member count.
2. Exact direct @State typed simple literals: decimal i32 number, boolean, simple quoted string, or empty string array. Recognize only one direct ordinary method statement assigning an appropriate primitive literal or pushing a single proved ordinary string parameter onto the directly named string-array state. Unsupported/conditional/nested forms do not qualify. Reject unknown component receiver, optional/computed access, array escape/reassignment and unproved scalar writes without guessing aliases or runtime behavior.
3. Publish a heuristic possible_render_impact edge at the exact write expression's UTF-16 coordinate, with synthesizedBy arkui-state, runtimeVerified false, stateName and writeKind. Existing call traversal remains strict; impact includes the static relation. Raw persisted facts retain metadata; public source-free typed graph navigation exposes kind and site, not arbitrary metadata or the raw synthesizedBy/stateName/writeKind keys. Exact raw metadata is available through the persisted graph snapshot and raw comparator, not promised as a new CLI/MCP field. Suppress these native facts for compiler-covered source.
4. Advance native derivation .81 to .82. Warm full-index publication must retract affected edges and agree with a fresh index. No token or overall parity claims without independent actual evidence.

## Validation

Use exact unchanged original ArkUI state test fixture, both direct writer relations, read-only negative, typed public impact/callers/callees controls, removal/re-add and covered source. The original source-assertion identities are counted only after exact paired original replay, not inferred from the authored native tests.
