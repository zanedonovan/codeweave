## ADDED Requirements

### Requirement: Qualify explicitly declared Python top-level module files

The indexer SHALL emit a bounded Python packaging source hint only for a literal admitted setuptools top-level module layout, exact ordinary source and target file identities, and a clean top-level absolute from-import observation. It MUST NOT invent arbitrary sibling roots, infer installed modules, claim runtime lookup or infer invocation.

#### Scenario: Explicit module-file source dependency

- **WHEN** a held valid packaging declaration and exact captured ordinary module import observation identify the declared target Python file
- **THEN** the graph SHALL record one heuristic `possible_module_source_target` relation at the original module coordinate, with packagingDeclared true and runtimeVerified false, preserving raw references, unresolved counts and normal call/type resolution.

#### Scenario: Unproved or conflicting module authority

- **WHEN** the declaration or selected source is missing, omitted, changed, unsupported, ambiguous, over budget or covered by SCIP, or an admitted conventional/declared-root competitor or a fixed conflicting packaging marker is present
- **THEN** the new source hint MUST abstain rather than search by suffix or change ordinary import resolution. No runtime or unqualified platform authority is inferred.

#### Scenario: Revise declared source roots

- **WHEN** the accepted declared module layout or selected sources change
- **THEN** full publication MUST retract stale module-file hints, agree with a fresh index, preserve raw extraction facts and reject changed selected proof inputs before a no-op or publication.
