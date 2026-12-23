## ADDED Requirements

### Requirement: PHP property and file navigation based on declarations

Codeweave MUST distinguish a property of the current object from a method-local binding and MUST NOT label a potential virtual call as a verified runtime dispatch. File imports MUST NOT be inferred from an external PHP search path or a basename alone.

#### Scenario: Explicitly typed property
- **WHEN** a supported promoted or declared class property identifies a unique accessible nominal method
- **THEN** the graph links to that declaration and does not infer a target from a different local or a same-named class in another namespace.

#### Scenario: Insufficient evidence
- **WHEN** code uses an unresolved import, private target, ambiguous type, compiler-owned endpoint or dynamic receiver
- **THEN** no heuristic target is invented for that evidence.

#### Scenario: Explicit source-anchored include
- **WHEN** an ordinary local include unambiguously names a file relative to the declaring file itself
- **THEN** the graph can reference that indexed file; a runtime include_path override is not reported as proven.

#### Scenario: Changed declarations
- **WHEN** a previously selected target is removed, redirected, or becomes ambiguous
- **THEN** a full sync retracts or retargets the source-located relation and agrees with a fresh index.
