## ADDED Requirements
### Requirement: Ground native script dependency observations
Published Lua/Luau and R imports MUST distinguish a direct source declaration from data nested inside a dynamic expression.
#### Scenario: Literal import and binding
- **WHEN** a recognized unshadowed importer receives an accepted literal argument or a base R API's supported symbol spelling
- **THEN** preserve the local evidence and its original source anchor without claiming runtime availability.
#### Scenario: Computation, help, or shadowed loader
- **WHEN** a string belongs to a concatenation, nested call or help argument, the R name would be evaluated, or a local binding supplants the importer
- **THEN** no static import SHALL be attributed to that name from the site.
#### Scenario: Explicit module layout and retraction
- **WHEN** a source states an exact supported module layout with an admitted unique file and the literal call matches it
- **THEN** a qualified candidate file reference may be exposed with its assumptions; upon removing the evidence, warm sync MUST retract it, matching fresh indexing.
#### Scenario: External runtime hierarchy
- **WHEN** the relationship depends only on a Roblox instance, implicit package search order or package installation not present in the checkout
- **THEN** do not guess a module file by basename, suffix or incidental directory.
