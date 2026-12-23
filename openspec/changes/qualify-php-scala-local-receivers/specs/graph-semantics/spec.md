## ADDED Requirements
### Requirement: Declared local PHP and Scala dispatch
The index MUST NOT bind a receiver just because a method of that spelling exists.
#### Scenario: Explicit owner and compatible member
- **WHEN** a simple local is created with explicit new in PHP or Scala, or a PHP formal declares its class, and the niladic public instance member is uniquely declared in the same source scope
- **THEN** forward and reverse navigation may return that declaration, marked as possible virtual dispatch.
#### Scenario: Binding invalidated by an edit
- **WHEN** an input change introduces an ambiguous declaration, private member, unsupported binding or compiler-owned document
- **THEN** the fallback must withdraw the candidate and an updated archive must not retain an edge absent from an independent fresh index.
### Requirement: Preserve original cohort and scoped validation
Verification MUST distinguish unmodified reference behavior from authored source and compiler checks.
#### Scenario: Ordinary explicit construction
- **WHEN** measuring the PHP construction and formal slots or Scala explicit new on pinned resolution.test.ts
- **THEN** compare actual unmodified bodies in the same 32-row cohort; separately record private and mistyped controls and compiler observations, not runtime guarantees.
