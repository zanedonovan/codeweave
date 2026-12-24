## ADDED Requirements

### Requirement: Exact Kotlin compiler declaration authority

A Kotlin JVM compiler definition MUST bind its complete raw symbol only to a
unique actual supported declaration name at its exact source range and observed
compatible terminal descriptor and source owner form. The full graph row,
identifier, path, language, kind and complete source census MUST corroborate
that identity. Unsupported or ambiguous evidence SHALL NOT bind by generic
same-name enclosing fallback.

#### Scenario: An actual declaration and same-spelled receiver or overload

- **WHEN** a role1 occurrence covers the exact admitted declaration name with
  an observed compatible terminal and source owner form and complete unambiguous
  extracted graph census
- **THEN** the complete raw symbol binds only to that declaration, retaining
  disambiguators and never joining a nearby same-spelled declaration or use

#### Scenario: Shifted or unsupported definition

- **WHEN** the role1 occurrence is shifted to an identical recursive use, has
  wrong owner, terminal, spelling or range, unsupported, synthetic or recovered
  syntax, unknown Unicode position, duplicate graph row or ID, incomplete
  collision group or the same full symbol claimed by distinct declarations
- **THEN** abstain without generic enclosing fallback or fabricated unique join,
  preserving unrelated compiler authority

### Requirement: Exact Kotlin compiler invocation authority

A Kotlin JVM compiler reference MUST support an ordinary source call only on the
exact invoked terminal of a supported explicit ordinary call with compatible
Method descriptor and an individually certified unique containing caller.
Compiler import roles retain precedence. This certifies source invocation, not
runtime execution or virtual dispatch.

#### Scenario: Ordinary source invocation

- **WHEN** a nondefinition occurrence identifies the actual bare or terminal
  navigation callee of an explicit ordinary call and exact admitted source caller
  with a compatible Method descriptor
- **THEN** qualify the source call unless import role takes precedence

#### Scenario: A mention or unsupported invocation

- **WHEN** a nondefinition occurrence denotes a method value or reference, type,
  field, constructor, unsupported operator, infix, accessor, function-value,
  ambiguous owner or invalid coordinate form
- **THEN** preserve anchored reference or import as applicable without a
  fabricated ordinary call or runtime target

### Requirement: Kotlin compiler revision lifecycle

Kotlin compiler-derived evidence MUST participate in transactional current
source and accepted producer revision publication without stale or guessed
pins. Identical current inputs MUST remain a no-op.

#### Scenario: Changed or removed source authority

- **WHEN** source or producer changes, or compiler authority is removed
- **THEN** atomically rederive or reject stale inputs, retract obsolete pins and
  edges, retain old pinned readers, and agree with independent fresh indexing

#### Scenario: Unchanged current inputs

- **WHEN** the same source and accepted current compiler artifact are reapplied
- **THEN** the transaction is a no-op without stale or duplicate graph facts
