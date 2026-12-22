## Evidence and design

- Pinned `0be8aa41994daa80a3f2262bed4c6ff12dc4494b`: `__tests__/react-hoc-component.test.ts` (all four cases) and `frameworks-integration.test.ts` (JSX Route). Source text is fixture data, not executed.
- Phase-six control: real CLI found zero Page → Button sites, four unbound wrapper names classified as components, an already-correct Widget → useThing call, and an already-correct AppRoutes → Home reference.
- Prove supported top-level wrapper bindings using a TS/JS syntax tree, value imports from the exact published package and their local aliases. Preserve the actual render callback as lexical owner; do not rewrite or evaluate JavaScript.
- A render dependency requires a real JSX tag in the render owner's return expression, a non-shadowed value, and a unique applicable component declaration through the same module or existing ESM exports. Unknown, ambiguous and compiler-owned cases abstain. A syntax tag is not an imperative JavaScript call.
- Use the existing source graph and existing public callers/impact APIs. Keep separate route → component and declaring render owner → component concepts; do not emit the same natural site twice.
- Validate on original bytes, an import-corrected positive, and negative controls. Publish source data, CLI evidence, raw discrepancies and mutation controls separately rather than silently converting upstream omissions into positives.
