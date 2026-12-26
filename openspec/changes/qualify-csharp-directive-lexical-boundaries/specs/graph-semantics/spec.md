## ADDED Requirements

### Requirement: C# branch-neutral directives respect complete lexical content

The existing C# directive masking rule MUST preserve a matched directive-looking hash and its source text when the pinned lexical grammar proves it lies within a complete supported comment or literal content. It MUST NOT erase interpolation calls or alter their natural source coordinates.

#### Scenario: Directive-looking literal or comment text
- **WHEN** a physical directive-shaped line lies inside a complete block comment, verbatim/raw literal or the literal content of a complete interpolated string
- **THEN** leave that exact text unchanged and retain supported extracted documentation, interpolation reference sites and source coordinates.

#### Scenario: Actual directive or incomplete lexical authority
- **WHEN** the matched directive is genuine code (including embedded interpolation code), or complete lexical protection is not established
- **THEN** retain the existing bounded masking behavior and coordinate contract, without evaluating conditions or broadening accepted parsing semantics.
