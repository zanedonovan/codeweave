## ADDED Requirements
### Requirement: Explicit Razor type evidence
The index MUST NOT bind a class using only markup spelling. The supported source subset MUST respect the active _Imports.razor ancestry and skip ambiguous or compiler-owned evidence.
#### Scenario: An imported namespace distinguishes two CatalogBrand classes
- **WHEN** a component declares a field of that type and its folder imports exactly one qualifying namespace
- **THEN** the component references the corresponding class, not its namesake
#### Scenario: A binding changes or loses its evidence
- **WHEN** the enclosing import changes, is removed, or becomes ambiguous
- **THEN** a subsequent publication retracts the obsolete source link and agrees with a fresh index
### Requirement: Authentic checkout inventory
The compatibility report MUST distinguish real scanner results on Git fixtures from graph resolver or SDK-only predicates.
#### Scenario: Included gitlink under ignored ancestor
- **WHEN** the administrator opts a checked-out nested repository back in
- **THEN** the report records the scanner's actual file membership and embedded-root response, without traversing Git pointers outside the checkout
