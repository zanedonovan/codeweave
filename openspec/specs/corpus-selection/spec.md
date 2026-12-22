# Corpus selection

## Purpose
Define the boundary between the files visible to a local indexer and the subset admitted to extraction and publication.

## Requirements

### Requirement: Bounded repository input
The indexer SHALL select regular, supported source files under the requested repository, respect its documented exclusion rules and size limits, and exclude generated graph/build artifacts from the graph.

#### Scenario: Repository artifacts
- **WHEN** a checkout contains source plus the indexer's database or generated build directory
- **THEN** normal indexing analyzes the eligible source rather than recursively indexing its own output.

### Requirement: Explicit compiler evidence
The indexer SHALL accept explicitly supplied SCIP artifacts as additional evidence. It MUST NOT launch an untrusted repository's build or arbitrary compiler command as an implicit indexing step.

#### Scenario: No compiler artifacts
- **WHEN** only a checkout is supplied
- **THEN** the graph reports the static evidence it has and does not claim compiler verification.
