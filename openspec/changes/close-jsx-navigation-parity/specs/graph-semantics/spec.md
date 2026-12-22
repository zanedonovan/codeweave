## ADDED Requirements

### Requirement: Source-bound JSX element navigation
The published graph MUST represent a statically resolved JSX mount as a typed reference with JSX render provenance and MUST NOT label the syntax as an imperative JavaScript call.

#### Scenario: An imported forwardRef component in a JSX return
- **WHEN** the original “emits jsx-render edges” fixture defines React.forwardRef Button and Page returns its named import as JSX
- **THEN** the public callers and impact APIs include Page, and its indexed site has kind `references` with `synthesizedBy=jsx-render`; no Page → Button `calls` site exists.

#### Scenario: A React Router element and a real inner function call
- **WHEN** the original Route declares `element={<Home/>}` and the separate original Widget callback invokes `useThing()`
- **THEN** exactly one declaring render-owner → Home reference exists at the tag, distinct from Route → Home, while Widget → useThing remains a real `calls` relationship.

### Requirement: Authenticated React component wrappers
The published extractor MUST distinguish value imports of supported React and styled-components wrappers from similarly spelled, type-only, shadowed or unbound names.

#### Scenario: Original versus corrected wrapper declarations
- **WHEN** the original classification fixture uses imported React.forwardRef and styled wrappers but unbound forwardRef/memo spellings, and a corrected fixture explicitly imports those values
- **THEN** the original unsupported spellings MUST NOT acquire component identity merely by name; the corrected supported value aliases and inline callback bodies MUST be recognized.

#### Scenario: Precision and compiler ownership
- **WHEN** an input contains ordinary PascalCase config values, lowercase helpers, shadowed JSX aliases, an unrelated package, ambiguous exports or a compiler-owned endpoint
- **THEN** no heuristic render relationship to an unrelated or authoritative endpoint is produced; these controls and any limitations MUST be recorded separately from literal reference-suite pass counts.
