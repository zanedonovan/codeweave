## ADDED Requirements

### Requirement: Ruby load-path file dependency candidates

The indexer MUST admit a direct top-level prefix Ruby `require` with an ordinary slash-containing literal as a heuristic file import only when an exact admitted Ruby path or a unique path-component suffix candidate exists. The relation MUST mark runtimeVerified false and MUST NOT evaluate Ruby load paths, bind methods, or broaden relative-import mixin authority.

#### Scenario: An otherwise unused Ruby source file is required
- **WHEN** a caller uses a literal load-path `require "app/fetcher"` and the unique local file is `lib/app/fetcher.rb`
- **THEN** file dependence navigation includes the caller; existing relative-import dependencies remain unchanged.

#### Scenario: Ambiguous or unsupported loads
- **WHEN** a suffix is ambiguous, a loader is shadowed, a reference is nonliteral or outside the admitted root, a basename is external, or an endpoint has compiler authority
- **THEN** do not guess a load-path file relation.

#### Scenario: The admitted file set changes
- **WHEN** a candidate becomes ambiguous, or the competing source is removed
- **THEN** full publication MUST retract or restore the relation and agree with a fresh index.
