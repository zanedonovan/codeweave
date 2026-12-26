## ADDED Requirements

### Requirement: Explicit human summary of the selected published index
The Unix CLI SHALL accept `index --summary` as a mutually exclusive alternative to compact JSON and quiet. Its one-line symbol and relationship counts SHALL be the selected published repository's persisted node and explicit-edge counts at the revision returned by the completed index operation. The original held writer identity and advisory lease SHALL remain in use. The summary SHALL distinguish publication versus no-op and complete, partial or unqualified scan evidence.

#### Scenario: An index is created and indexed again unchanged
- **WHEN** an operator explicitly selects summary output for an initial and a subsequent unchanged index
- **THEN** the successful lines report actual persisted symbols and relationships at their selected revisions with updated or unchanged status, even on a no-op.

#### Scenario: Partial graph publication
- **WHEN** the successful publication contains partial scan evidence
- **THEN** the summary explicitly reports partial and the actual persisted counts, including on an unchanged reuse.

#### Scenario: Incompatible output or unavailable identity
- **WHEN** summary is requested together with JSON or quiet, or on an unsupported platform
- **THEN** the CLI refuses before entering the writer.
- **WHEN** publication, managed-archive completion or summary evidence fails
- **THEN** no successful summary is emitted; any completed publication is not rolled back by the optional read.

#### Scenario: Existing interfaces
- **WHEN** summary is not explicitly requested
- **THEN** ordinary index JSON, quiet, sync, graph publication and revision contracts remain unchanged.