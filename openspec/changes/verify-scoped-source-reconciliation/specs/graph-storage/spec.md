## ADDED Requirements
### Requirement: Selective source publication
An explicit scoped sync MUST update only selected live sources, combine them with prior source-free binding evidence, refresh affected relationships, and publish atomically. Unsupported proofs MUST NOT silently invoke full reconciliation.
#### Scenario: An unrelated dirty buffer
- **WHEN** a scoped update changes a certified TypeScript export while a sibling is dirty or unparsable
- **THEN** the sibling's previous graph facts remain in effect, unchanged references are retried, and the next nonmutating changes query still shows the sibling.
#### Scenario: Unsupported or untrusted input
- **WHEN** the request cannot reproduce selection, runtime or symbol binding evidence safely
- **THEN** it fails without changing the prior snapshot.
### Requirement: Attempted sites are not pending
Published resolution health MUST distinguish never-attempted sites from unresolved sites whose resolver pass completed.
#### Scenario: Missing export
- **WHEN** an explicit relative import has been tried but has no matching target
- **THEN** it is not counted as pending and cannot create an invented cross-file edge.
