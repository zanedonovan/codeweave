## ADDED Requirements

### Requirement: Exact Go compiler definition evidence

A Go compiler definition MUST bind only a unique extracted compatible
declaration at its actual identifier range and terminal descriptor kind.
Same-spelled body uses, unsupported local declarations, malformed source
or ambiguous graph anchors SHALL NOT bind the compiler identity by fallback.

#### Scenario: An exact source definition and another same-spelled use

- **WHEN** a definition range covers a unique actual declaration name with a compatible method, type or term descriptor
- **THEN** the complete raw compiler symbol binds that declaration, not a nearby use or enclosing span

#### Scenario: An altered definition range points inside its body

- **WHEN** a definition range denotes a recursive call, wrong token, duplicate graph anchor/ID or incompatible descriptor
- **THEN** the definition remains unmatched, and no new graph declaration is invented

### Requirement: Go compiler invocation evidence

A Go compiler reference MUST support a source call only at the actual
terminal invoked name on a clean source CST with a Method descriptor.
Compiler import roles retain precedence; this is source invocation evidence,
not a dynamic dispatch or execution claim.

#### Scenario: Invoked function or merely a value

- **WHEN** a reference covers the actual source callee and carries a Method descriptor
- **THEN** it supports a source-level call unless compiler roles identify an import; bare values, callback variables, type conversions and noncallee names do not

#### Scenario: Source or compiler authority changes

- **WHEN** regenerated source or artifact evidence changes or authority is explicitly removed
- **THEN** exact qualified navigation is rederived or retracted, and warm publication agrees with a fresh index
