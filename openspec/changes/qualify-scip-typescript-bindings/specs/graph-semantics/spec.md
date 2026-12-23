## ADDED Requirements
### Requirement: Check JavaScript-family compiler declaration coordinates
The index MUST NOT bind a JavaScript-family compiler definition solely because a matching graph declaration encloses the occurrence.
#### Scenario: An identical token appears in a method body
- **WHEN** a definition occurrence points at the repeated spelling of the method inside its body and not its declaration identifier
- **THEN** the occurrence MUST NOT bind that method, and an external reader MUST NOT join through it
#### Scenario: Authentic same-named declarations
- **WHEN** a compiler provides distinct full IDs and exact source identifier ranges for two supported declarations with the same spelling
- **THEN** their references SHALL remain distinct after indexing, repeated sync and independent fresh indexing
### Requirement: A suffix must identify one complete indexed path
The index MUST prefer exact document paths, and otherwise only accept a unique whole-component suffix.
#### Scenario: Suffix collision or literal wildcard spelling
- **WHEN** two full paths end in the same requested suffix, or a superficially similar path differs in a literal underscore or percent character
- **THEN** neither ambiguity nor wildcard interpretation SHALL create a compiler ownership match
### Requirement: Distinguish an invoked JavaScript token from other uses
For an ordinary JavaScript-family call, a compiler reference MUST only be classified as a call when its range is the invoked identifier or terminal member name in a call expression with ordinary arguments.
#### Scenario: An indexed method on an expression-valued receiver
- **WHEN** a compiler occurrence covers the terminal method name in a real ordinary call such as `new Utility().plain()`
- **THEN** the edge SHALL use the actual compiler identity and ordinary call kind without guessing a receiver from a name
#### Scenario: Function value or render syntax rather than an ordinary call
- **WHEN** the same symbol is merely returned, used as an argument or rendered in JSX
- **THEN** this rule MUST NOT promote that occurrence to an ordinary call
