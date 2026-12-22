## ADDED Requirements

### Requirement: Declared Pascal statement receiver
The native graph MUST attribute a supported Pascal method statement to its source owner only when its class and unique niladic method are supported by local class and lexical evidence, distinct from property access or dynamic execution.

#### Scenario: Explicit return type competes with a name-only decoy
- **WHEN** a same-unit class function names the local return class and a niladic instance procedure is called on its result
- **THEN** the call navigates to that class's declaration and not a same-name declaration in a decoy class.

#### Scenario: Bare statement versus property or ambiguous scope
- **WHEN** a typed parameter or local is the receiver of a bare niladic method statement
- **THEN** that method is eligible; property assignment/read, conflicting declarations, implicit with scopes and compiler-owned files do not create such edges.

### Requirement: Go multiple returns require actual binding
The native graph MUST distinguish a tuple-returning call from a local variable bound to a concrete slot of its result.

#### Scenario: A local receives a concrete result
- **WHEN** a direct unambiguous factory returns a local concrete type and error, and a short variable declaration binds them before invoking a method on the first local
- **THEN** the method can be linked by declared type in that lexical scope, but not to a same-named decoy.

#### Scenario: A tuple is used as a single value
- **WHEN** the method is invoked directly on a two-valued call, shadowed binding, wrong slot or unresolved factory
- **THEN** the tuple-derived link is not produced, regardless of the original literal fixture expectation.
