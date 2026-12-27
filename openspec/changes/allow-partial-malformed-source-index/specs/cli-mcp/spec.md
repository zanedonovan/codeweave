## ADDED Requirements

### Requirement: Partial local index publication
Ordinary full CLI index and sync MUST omit native rejected parse trees and atomically publish remaining good-file facts. The scan MUST record omissions separately and disclose partial results. The --strict option, selected sync, library, watch and hooks MUST retain prior rollback. SCIP, parser limits, I/O, storage and contract errors MUST stay fatal.

#### Scenario: An indexed source becomes malformed
- **WHEN** a full local scan encounters a rejected parse tree
- **THEN** omit that file and its previous raw and derived symbols, preserve its actual failed-source digest in the partial revision, and make the omission visible in scan accounting and query results.

#### Scenario: The malformed source is fixed
- **WHEN** the next full scan successfully extracts the previously omitted source
- **THEN** index it normally and clear the omission count when no other malformed sources remain.

#### Scenario: Strict or selected indexing
- **WHEN** the caller requests --strict for a full scan, or selects a scoped update
- **THEN** preserve atomic failure behavior; --strict is redundant for selected updates. Partial snapshots MUST NOT grant complete derived-repair or selected-sync authority.
