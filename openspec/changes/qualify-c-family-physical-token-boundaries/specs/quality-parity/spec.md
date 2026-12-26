## ADDED Requirements

### Requirement: C-family physical and lexical boundary verification

Verification SHALL exercise the existing bounded C-family guard and raw literal normalization rules with exact physical source layouts, token boundaries and raw visitor identity. These authored controls MUST remain distinct from original upstream parity and MUST NOT broaden supported syntax.

#### Scenario: Mixed physical lines and composed annotation masks
- **WHEN** a bounded guard contains blank lines, multiline comments or Unicode and an independent recognized annotation follows it
- **THEN** the focused controls SHALL verify the existing 40-body-line limit, exact original UTF-16 layout and raw visitor coordinates, idempotence, and absence of fabricated hidden declarations.

#### Scenario: Raw token delimiter and directive boundaries
- **WHEN** prefix/delimiter variants, premature closes, recognized EOF, escaped multiline strings and directive/comment lookalikes coexist with ordinary C++ declarations
- **THEN** controls SHALL distinguish the exact supported lexical token shapes from invalid or unqualified forms and verify only actual supported declarations and calls. A compiled overbound delimiter mutation must fail without modifying production behavior in the accepted verification revision.
