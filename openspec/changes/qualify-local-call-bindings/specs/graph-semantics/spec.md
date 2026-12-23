## ADDED Requirements
### Requirement: Source-owned same-file callable navigation
A lexical name match SHALL NOT override a known nearer binding without a source-backed callable declaration.

#### Scenario: Bare call through a competing local binding
- **WHEN** a JS/TS bare call would otherwise resolve to a same-file function, but its source occurrence belongs to a locally shadowing parameter, destructured, catch, noncertified variable or noncallable runtime declaration binding
- **THEN** the heuristic SHALL NOT attach that unrelated function to the call site.

#### Scenario: Ordinary source-backed call
- **WHEN** the existing graph already has a unique compatible declaration and the nearest lexical binding at the identical source occurrence is its own callable declaration, without a competing binding or write
- **THEN** the local-binding veto SHALL NOT remove that existing relation, including the supported standalone function or variable-initialized callable case.

#### Scenario: Source-only publication evidence
- **WHEN** edits change or restore the lexical binding, or a compiler-owned file supplies authoritative graph observations
- **THEN** cold, warm and eligible selective publication SHALL agree on heuristic abstention and never overwrite an authoritative compiler relation. No source body is persisted merely for this guard.

#### Scenario: Original injected-context comparisons
- **WHEN** a reference test relies on an injected mock candidate, matcher-internal confidence score, undocumented memo count or lexical-only helper
- **THEN** record the original assertion outcome separately. No equivalent native result may be inferred from invented inputs or fabricated helper behavior.
