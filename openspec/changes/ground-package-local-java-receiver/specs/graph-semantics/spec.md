## ADDED Requirements
### Requirement: Source-owned Java local member
The index MUST NOT infer a Java method from its bare member name.
#### Scenario: Same compilation unit
- **WHEN** a caller constructs an ordinary concrete class in its compilation unit and immediately invokes an accessible compatible method
- **THEN** the supported call navigates to that declared method as a possible virtual target, including package-private access in that unit.
#### Scenario: Unsupported candidate
- **WHEN** the class or method is ambiguous, private to another class, re-bound, or compiler-owned
- **THEN** unsupported native navigation is withheld and does not survive reindexing after a source edit.
