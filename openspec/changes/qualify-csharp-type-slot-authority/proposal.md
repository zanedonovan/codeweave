# Qualify explicit C# nominal type-slot references

## Why
The source-only C# declaration-slot resolver currently refuses dotted names and files with alias imports. The retained Roslyn 4.11.0 compiler witness (`verification/csharp_type_slots/compiler-after.json`, SHA-256 `86f758086f0804e7bcb0abe469278a77bfae356883150eeac78e71ef26d02281`) emitted both exact authored three-file fixtures without diagnostics. `Other.Box` in a method return type targets the public top-level class in `Other.cs`, at UTF-16 column 46; the explicit local alias `using Alias=Other.Box;` targets that same class at alias-use column 63. Native observation in that historical receipt was empty for both. Remeasure the same bytes with the current public executable before changing source. These are valid source dependencies useful to agent navigation and impact, not a way to make malformed upstream tests pass.

## What changes
- Add a conservative explicit dotted/compilation-unit alias authority branch to the existing C# declared type-slot bridge. Admit ordinary non-generic top-level public declarations only.
- Preserve the exact raw source observation, use the actual terminal identifier UTF-16 position for a qualified published reference, and bind to the unique source-scoped target. Local alias uses point at the actual alias token.
- Keep existing unqualified semantics, framework dispatch, compiler-authoritative SCIP and full-scan/revision authority. Unknown or competing scopes fail closed.
- Verify compiler-positive, compiler-negative, raw/published occurrence, migration, no-op/retraction and selected mutation controls. No shipping compiler dependency, code execution, classpath or runtime proof.

## Impact
`crates/indexer/src/mediatr/type_slots.rs` and a narrowly scoped shared name/census helper, existing index publication/derived revision as required, native C# slot tests and independently replayable authored CLI/compiler controls. Keep every prior raw body and its status untouched. No new raw upstream denominator credit. Global/static/extern/unsafe aliases, arbitrary project evaluation, nested/generic type qualification, general C# lookup, and Razor changes are non-goals.
