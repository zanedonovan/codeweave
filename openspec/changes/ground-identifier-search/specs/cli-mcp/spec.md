## ADDED Requirements
### Requirement: Bounded definition-backed lexical retrieval
The existing read-only explore endpoint SHALL distinguish exact identity or path, genuine name-segment matches and incidental prose or filename overlap. Supplementary matches SHALL come from in-scope indexed declaration names, not source content, and SHALL NOT create relationship or execution evidence.
#### Scenario: Field bag and plural ambiguity
- **WHEN** a caller supplies camel-case field tokens or plural prose and more than one spelling of a word matches one definition
- **THEN** the system can locate published definers on name boundaries, counts each word once, and never derives corroboration from multiple spellings of that one word.
#### Scenario: Scope and content are independent
- **WHEN** the archive contains a namesake in a different repository, a protected file, or unretained content
- **THEN** secondary lexical retrieval does not widen the selected search scope or expose that content; exact identity and path are not displaced by a weak prose match.
