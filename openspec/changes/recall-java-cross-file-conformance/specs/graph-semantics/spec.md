## ADDED Requirements

### Requirement: Bounded Java cross-file factory-result conformance
The indexer MUST admit a source-anchored static factory-result call to a uniquely selected ordinary niladic instance method on a source-declared same-package sibling superclass or default interface. It MUST preserve existing local member precedence, reject ambiguous, unsupported and compiler-owned paths, and identify the relation as runtime-unverified.

#### Scenario: An inherited member is in a same-package sibling
- **WHEN** a supported static factory chain has an exact declared local result whose single ordinary parent is a unique admitted sibling declaration without imports
- **THEN** the graph may navigate to the selected source member, rather than a decoy with the same spelling

#### Scenario: A nearer declaration, ambiguity or compiler proof blocks lookup
- **WHEN** a nearer declaration is unsupported, the target path competes, scope is unknown or incomplete, the hierarchy cycles or a compiler owns an endpoint/intermediate
- **THEN** do not guess a cross-file member relation; edits and deletions retract or restore the relation in agreement with a fresh index
