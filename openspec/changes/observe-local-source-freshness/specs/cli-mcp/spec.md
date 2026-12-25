## ADDED Requirements

### Requirement: Explicit sampled local source freshness

An operator MAY opt in to local stdio source freshness only with an explicitly selected archive, repository and fixed checkout. Node and explore for that selected repository SHALL use one cancellable published read view for the graph, checkout binding and sampled file observations. The operation MUST NOT return newly read checkout text, inspect arbitrary caller paths, inspect other repositories or change the shared/default tool surface.

#### Scenario: Same-size and same-mtime edit after index
- **WHEN** a returned indexed file is modified without changing its size or mtime
- **THEN** the sampled digest reports drift, any retained body for that sampled file is omitted and the coordinate caveat remains.

#### Scenario: Match or deliberate resync
- **WHEN** indexed bytes match the sampled file, including an identical rewrite or after successful resync
- **THEN** the observation reports a match and source availability remains solely governed by snapshot retention.

#### Scenario: Unbound or foreign checkout
- **WHEN** a request selects a different repository or the operator-provided checkout does not bind to the selected archived repository
- **THEN** the system does not probe that filesystem for freshness; an unbound same-repo observation is refused.

#### Scenario: Bounded sample
- **WHEN** more than four distinct returned local files are eligible or the file is protected, unsafe, missing or too large
- **THEN** uninspected or absent evidence is explicit; the service does not assert whole-checkout freshness.
