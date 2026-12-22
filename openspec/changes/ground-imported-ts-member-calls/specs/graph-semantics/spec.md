## ADDED Requirements
### Requirement: Imported TypeScript member call navigation
A local index MUST resolve eligible ordinary calls through an explicit imported class or an explicitly annotated argument to the matching scoped member and MUST NOT label structural signatures as observed implementations.
#### Scenario: Explicit static class method
- **WHEN** a caller uses a named value import of a directly exported class and invokes a unique public compatible static method
- **THEN** the caller and callee queries expose that method, not an instantiation of the class or a member of another equally named class
#### Scenario: Declared callable property
- **WHEN** an ordinary parameter is annotated with an explicitly imported object type alias and invokes its matching callable property
- **THEN** navigation reaches that source signature and distinguishes the declared contract from an implementation; an unrelated concrete class with that member has no such caller
#### Scenario: Incompatible or changed binding
- **WHEN** the binding is shadowed, inaccessible, not callable, ambiguous, compiler-owned, arity-incompatible, or removed on sync
- **THEN** no inferred call to that member survives publication and a fresh index agrees
