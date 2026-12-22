## Evidence boundary

Parse non-generic, non-derived, named module-level class declarations. Recognize an explicit readonly parameter property of a unique ordinary constructor with a simple imported type. Resolve the binding through the existing module resolver, never global name matching. Only direct unconditional single-return this.field.method() expressions in the immediate owning method, with unique public nonstatic implementation of matching zero-argument signatures in this slice (no argument type inference). Skip optional/computed members, overloads, type parameters, duplicate or shadowing declarations, access violations, non-relative or wildcard ambiguous imports and compiler-covered files. Output records static declaration evidence with physical line/column and runtimeVerified:false.

## Validation

Use the original six-file source extracted unchanged from the pinned test; independently read diagnostics and resolved callee declaration from the real TypeScript checker with no emit and no user project plugins. Then measure all four target endpoints and call-site lines via SQLite/CLI/MCP on the exact candidate. Wrong import/same-name decoy, private/static/optional/overload/shadowed/unresolved variants must not receive an invented edge, even if an expression lexically looks similar. An independent pure graph fixture tests grouping separately.
