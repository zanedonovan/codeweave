## ADDED Requirements

### Requirement: Explicit pinned local navigation
The ordinary local CLI SHALL provide `navigate-index` over one explicitly selected existing archive and published repository. It MUST use one pinned read view with existing navigation guards. An optional expected revision MUST equal that view's current revision. It MUST NOT infer a checkout, repository, or other revision, initialize an archive, or acquire writer authority.

#### Scenario: Explicit current published view
- **WHEN** a caller supplies an existing archive and published repository, with no expected revision or the exact held revision
- **THEN** the command evaluates navigation on that view and identifies the repo and revision in its response

#### Scenario: Absent, invalid, or disallowed authority
- **WHEN** archive/repository selection is missing or invalid, the repository is unknown or unindexed, navigation is disallowed, or the expected revision differs
- **THEN** the command refuses without initializing, repairing or changing the graph or choosing a substitute scope

### Requirement: Exact existing graph navigation
The command MUST delegate only `bfs`, `dfs`, `path`, `hierarchy`, `callGraph`, and `usages` to the existing local graph SDK. It MUST preserve exact ID selection, direction, filters, bounds, normalized edge evidence, result shapes and SDK missing-ID behavior. It MUST NOT infer relationships, rank names, or add source, query, indexing or mutation authority.

#### Scenario: Valid bounded static navigation
- **WHEN** a valid typed operation is requested for exact IDs on the held graph
- **THEN** its structured result agrees with the direct SDK on that view, including directed witnesses, parallel sites, filters and existing bounds

#### Scenario: Absent, same-name or foreign-only IDs
- **WHEN** an ID is absent from the selected repository or denotes a different same-name symbol there or elsewhere
- **THEN** only exact selected-repository matches participate and SDK empty-result or null behavior is preserved without name fallback or foreign expansion

### Requirement: Strict complete bounded navigation transport
The command MUST accept exactly one typed stdin object within 2 MiB, reject duplicate decoded or unknown fields including nested options, and validate operation-specific types and bounds. It MUST retain every SDK load, traversal and encoding limit and bound the whole compact reply to 512 KiB before stdout. Semantic, input, authority or encoding refusal MUST emit no JSON.

#### Scenario: Malformed or excessive request
- **WHEN** the request has an invalid shape, unknown or duplicate fields, wrong types, excessive input, depth, node or filter limits, or violates an SDK load/result bound
- **THEN** the command refuses without emitting a partial JSON result or expanding authority

#### Scenario: Complete bounded response
- **WHEN** an authorized request produces a bounded SDK result
- **THEN** the CLI emits its complete compact JSON envelope followed by one newline, and physical output failure is not reported as success

### Requirement: Honest static graph evidence and unchanged boundaries
The CLI MUST preserve the SDK's partial and truncated signals and existing normalized graph semantics. Empty or untruncated results MUST NOT be presented as complete checkout or runtime evidence. It MUST NOT read checkout or retained source, alter inspect-index or other output contracts, widen MCP/HTTP discovery or grants, or change the graph, schema or derivation epoch.

#### Scenario: Partial evidence or bounded traversal
- **WHEN** stored diagnostics qualify the graph as partial or the SDK returns a budget-truncated walk or usage result
- **THEN** the corresponding signals and exact admitted result are preserved, without inferring unobserved evidence or runtime reachability

#### Scenario: Unretained or changed checkout and existing agents
- **WHEN** source is unretained, retained, changed, or absent, or an existing MCP/HTTP client lists or invokes tools
- **THEN** local navigation returns only held metadata, and the new local command does not change existing transport discovery or authorization
