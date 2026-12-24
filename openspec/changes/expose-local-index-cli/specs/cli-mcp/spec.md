## ADDED Requirements

### Requirement: Explicit local typed index observation
The ordinary local CLI SHALL provide `inspect-index` over one explicitly selected existing archive and published repository. It MUST use one pinned read view and existing read-only configuration guards. An optional expected revision MUST equal that view's current revision; it is not historical retrieval. No checkout discovery, implicit repo selection, index creation or writes are authorized.

#### Scenario: Explicit pinned view
- **WHEN** an operator selects an existing archive and published repo, with no expected revision or the exact held revision
- **THEN** the successful response identifies that repo and revision and describes only that snapshot

#### Scenario: Missing authority or stale revision
- **WHEN** explicit archive or repo selection is missing, the archive is invalid or absent, the repo is unknown or unindexed, the navigation configuration disallows the read, or the expected revision differs
- **THEN** the command refuses without initializing, repairing or changing the graph, and never chooses another repository or revision

### Requirement: Preserve existing exact metadata selection semantics
The CLI MUST dispatch existing typed catalog requests to the existing SDK without altering selectors, result fields, scope or budgets. A separate `nodesByIds` request MUST delegate to the existing exact ID-batch API and return its metadata map with the held repo and revision. No source, arbitrary SQL, ranking, provider inference or target-resolution authority is added.

#### Scenario: Existing catalog requests
- **WHEN** one valid stats, nodes, edges, files, namesByFiles or scipInventory request is supplied
- **THEN** its structured result agrees with the direct SDK on the same published view, including exact raw stored identities, nullable fields and local pin counts as applicable

#### Scenario: Exact IDs with duplicate, absent or peer-only matches
- **WHEN** the ID batch contains repeated IDs, missing IDs, same-name symbols or IDs present only in another repo
- **THEN** it returns only distinct exact matching IDs in the selected repo, without source, name fallback or peer expansion

### Requirement: Bound the complete local JSON transport
The command MUST accept exactly one typed stdin request within 2 MiB encoded bytes, reject unknown or duplicate fields, and retain every SDK budget. It MUST verify the complete compact JSON response fits the catalog 512 KiB or batch 4 MiB encoded cap before writing successful output. Semantic, authority or bound refusal MUST emit no JSON on stdout and MUST NOT return partial catalog results.

#### Scenario: Invalid request or complete result over budget
- **WHEN** the request is malformed, contains duplicate or unknown fields, wrong types or multiple values, exceeds the input cap, or the complete SDK selection or serialized JSON exceeds its bound
- **THEN** the command fails without partial output or access to a different source or scope

#### Scenario: Complete bounded success
- **WHEN** one authorized typed request produces a complete response within all bounds
- **THEN** stdout contains one compact JSON value followed by one newline, using the existing typed fields; physical output failure is not reported as success

### Requirement: Preserve existing agent and archive boundaries
The new local command MUST NOT add MCP/HTTP tools, widen discovery or allowlists, read checkout bodies, change other CLI result formats, or mutate the published graph, schema or derivation epoch.

#### Scenario: Source absent, moved or changed
- **WHEN** an indexed file has no retained source, or its checkout is changed or absent, and the already published metadata is requested
- **THEN** the answer remains metadata from the selected view and contains no live or retained source body

#### Scenario: Existing agent transport
- **WHEN** a caller lists or invokes MCP/HTTP tools after this change
- **THEN** the local CLI selection is not a newly exposed capability and existing authorization behavior is unchanged
