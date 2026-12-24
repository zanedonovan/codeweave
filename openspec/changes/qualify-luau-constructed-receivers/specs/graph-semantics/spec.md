## ADDED Requirements
### Requirement: Bounded Luau constructed prototype navigation
Luau receiver navigation MUST require a supported source-proven local prototype, its actual compatible declared method and explicit fresh receiver binding. It MUST NOT infer a nominal dispatch target from an unbound structural annotation.
#### Scenario: An ordinary numeric local prototype is constructed
- **WHEN** a module-local table's niladic factory and numeric member are source-proven and the exact caller uses a stable fresh local
- **THEN** the graph preserves possible local method navigation with runtime unverified
#### Scenario: Unsupported annotations or changed binding
- **WHEN** a type annotation is unsupported, the table/method/binding changes, or compiler authority is present
- **THEN** no invented candidate is published, stale evidence retracts, and warm publication agrees with fresh indexing
