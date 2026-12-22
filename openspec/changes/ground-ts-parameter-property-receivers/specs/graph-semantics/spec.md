## ADDED Requirements

### Requirement: TypeScript calls through proven readonly constructor properties

The indexer SHALL bind an ordinary this.property.method() call to a single public instance declaration only when a uniquely owned supported constructor parameter-property has an explicit local imported class type and the method/arity can be established. It SHALL retain source position and static, not runtime, provenance. Unsupported or ambiguous input MUST NOT be resolved merely because method names coincide.

#### Scenario: Two directories contain same-named services
- **WHEN** each controller's constructor imports its own service type and calls that instance's declared method
- **THEN** each call site points only to the corresponding declared method and can be found through incoming and outgoing navigation

#### Scenario: Lexical resemblance does not prove a receiver
- **WHEN** a property is optional, non-owned, ambiguously imported, or the target is inaccessible, overloaded or static
- **THEN** this rule emits no call link
