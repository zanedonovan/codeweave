## ADDED Requirements
### Requirement: Scope ColdFusion declarations and component paths
CFML facts SHALL be attributable to literal source and the actual enclosing declaration, not an assumed deployment mapping.
#### Scenario: Nested declarations and grammar islands
- **WHEN** a CFML tag component contains tag methods, nested functions and embedded CFScript/CFQuery
- **THEN** extract members and literal declaration attributes from the proper grammar and retain original source coordinates; a nested helper MUST NOT become a component method.
#### Scenario: Caller-visible path
- **WHEN** a literal relative or root-spelled dotted reference identifies one admitted component of the required kind
- **THEN** publish possible source navigation with declaration-owned endpoints, without asserting runtime resolution.
#### Scenario: Mapping, ambiguity, or rebinding
- **WHEN** correspondence depends on an undeclared mapping, a DI name, a reassigned or ambiguous receiver, or a duplicate case-folded component
- **THEN** abstain and remove stale derived links upon reindex; do not infer a runtime binding from a coincidentally named file.
