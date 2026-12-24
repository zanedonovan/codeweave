## ADDED Requirements
### Requirement: Ordinary local receiver declaration evidence
Receiver navigation MUST preserve exact source and declaration identity and MUST NOT claim arbitrary runtime dispatch or infer by a bare member name.
#### Scenario: An ordinary Ruby local is freshly constructed
- **WHEN** a unique ordinary class, stable local niladic construction and exact instance member are supported in the same source unit
- **THEN** the graph preserves the instantiation and exposes possible navigation to the declared method
#### Scenario: A Dart receiver has a declared local nominal type
- **WHEN** a fresh local or unambiguous nonnullable typed parameter references the uniquely declared local class and compatible accessible method
- **THEN** the exact source call supports possible virtual navigation, without selecting a same-named neighbor or claiming observed invocation
#### Scenario: A declaration, binding or source scope changes
- **WHEN** ambiguity, a competing assignment, unsupported syntax or compiler ownership invalidates the proof
- **THEN** the heuristic candidate is withheld or retracted, and warm publication agrees with a fresh index
