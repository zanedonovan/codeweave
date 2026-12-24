## ADDED Requirements

### Requirement: Exact Java compiler declaration evidence

A Java compiler definition MUST bind only a unique extracted compatible
declaration at its actual identifier range and terminal descriptor kind.
Same-spelled body uses, unsupported local or synthetic forms, malformed
source and ambiguous graph anchors SHALL NOT bind by enclosing fallback.

#### Scenario: An actual declaration and same-spelled receiver or overload

- **WHEN** a compiler definition covers a unique actual declaration name
  at its exact source range and its terminal descriptor is compatible with
  the certified declaration kind and actual extracted row
- **THEN** the complete raw compiler symbol binds that declaration, not
  another same-named receiver, overload or nearby body use

#### Scenario: Shifted or unsupported evidence

- **WHEN** a compiler definition denotes a recursive body call, wrong
  token, duplicate coordinate or graph ID, unsupported constructor/local
  form, or incompatible descriptor
- **THEN** that definition remains unmatched without synthetic rows,
  source-spelling guesses or a fallback to an enclosing declaration

### Requirement: Exact Java compiler invocation evidence

A Java compiler reference MUST support an ordinary source call only at the
actual invoked identifier of a clean method-invocation expression with an
appropriate Method descriptor. Compiler import roles retain precedence.
This certifies source invocation, not runtime dispatch or execution.

#### Scenario: Ordinary source invocation versus mention

- **WHEN** a compiler reference covers the actual invoked method name
  and is a Method descriptor
- **THEN** it supports the source-level call unless compiler roles
  identify an import; field reads, method references, argument values,
  annotations, type references and unproved constructor syntax do not

#### Scenario: Publication after source or artifact changes

- **WHEN** regenerated source or artifact evidence changes, source
  becomes stale, or authority is explicitly removed
- **THEN** qualified navigation is rederived, safely rejected or
  retracted as appropriate; warm publication agrees with fresh indexing
  and unchanged inputs no-op
