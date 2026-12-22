## ADDED Requirements

### Requirement: Attribute local Java static-factory result method calls
The index MUST bind a supported chain only when the receiver type, factory, declared result, member and enclosing caller are supported by local source evidence. It SHALL not fall back to another class merely sharing a method name.

#### Scenario: An explicitly declared static factory supplies a concrete return type
- **WHEN** an indexed Java method calls a local static factory on a uniquely identified source type and invokes an accessible zero-argument method on its statically declared local result type
- **THEN** record a heuristic calls edge on the observed call site to that declaration, including unambiguous superclass or interface default members
- **AND** avoid claiming virtual dispatch was observed.

#### Scenario: No unique visible source member or binding exists
- **WHEN** a receiver is value-shadowed, a needed type or overload is ambiguous, import evidence is unresolved, or the file is covered by SCIP
- **THEN** do not emit this inferred edge. A warm rescan after removal of type/method evidence MUST remove obsolete inferred edges.
