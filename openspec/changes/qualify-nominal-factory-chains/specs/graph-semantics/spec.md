## ADDED Requirements

### Requirement: Resolve only source-qualified local nominal result chains

The graph SHALL preserve the declared nominal result type and reject ungrounded links to namesakes in Swift, Dart and C#. A call to an accessible, unambiguous declared instance method MUST remain distinct from an allocation or an observed runtime target.

#### Scenario: Positive Swift and Dart receiver

- **WHEN** a Swift factory's explicit local result or proven constructor receives the correct argument labels and types, or a Dart static or named factory yields a known local class with a unique applicable instance method
- **THEN** the graph SHALL resolve the declared member from that class (or the supported single local Dart superclass), never from an unrelated class, and preserve the call site.

#### Scenario: Ordinary Dart object creation

- **WHEN** an unambiguous local generative constructor is called with supported argument evidence
- **THEN** the graph SHALL expose instantiation of its class and MUST NOT turn an unnamed constructor into a fictional member call.

#### Scenario: C# accessibility and ambiguity

- **WHEN** a different non-derived class invokes a default-private factory or member as in the pinned resolution.test.ts C# samples
- **THEN** the graph MUST NOT invent the inaccessible chain. An otherwise equivalent accessible public or internal supported declaration SHALL be independently eligible.

#### Scenario: Reject invalidated or unproved bindings

- **WHEN** a required declaration vanishes or is ambiguous, shadowed, inaccessible or compiler-owned, or supported signature/constructor evidence fails
- **THEN** inferred links MUST NOT be published even if another visible type has a member with the same spelling.
