## ADDED Requirements

### Requirement: Exact Python compiler name and invocation evidence

A Python compiler definition MUST bind only a unique extracted declaration at
its actual identifier range. A same-spelled use or ambiguous anchor SHALL NOT
bind the identity through an enclosing-body or bare-name fallback.

#### Scenario: An actual declaration and its recursive use
- **WHEN** a compiler occurrence denotes a unique actual declaration identifier
- **THEN** the complete raw compiler symbol binds that declaration, not another same-spelled location

#### Scenario: An altered definition range points inside its body
- **WHEN** a definition range covers a same-spelled recursive call, ambiguous graph anchor, or unsupported/invalid source
- **THEN** the compiler definition is not bound by an enclosing-span or bare-name fallback

### Requirement: Python compiler invocation evidence

A Python compiler reference MUST support a source call only at the actual
invoked identifier or terminal attribute on a clean call expression. A
parenthesized single callable preserves invocation; import roles retain
precedence. This is not a runtime execution claim.

#### Scenario: A callable is invoked or merely referenced
- **WHEN** a reference covers the actual invoked identifier, including a sole-child parenthesized callable or terminal attribute
- **THEN** it supports a source-level call while bare values and arguments remain references, unless the compiler identifies an import

#### Scenario: Compiler inputs or source change
- **WHEN** regenerated source/SCIP evidence changes or authority is explicitly removed
- **THEN** exact qualified navigation is rederived or retracted, and warm publication agrees with a fresh index
