## ADDED Requirements

### Requirement: Explicit local stdio navigation grant
The server MUST append `spannercg_navigate_index` only for explicit local stdio `serve --local-navigation` with an existing archive and repo selected by command line or environment. It MUST refuse project-root/worktree-start authority in this mode and preserve existing archive/repo readiness. It MUST NOT add this grant to ordinary catalog selection or infer it from a checkout or connection.

#### Scenario: Explicit opt-in local server
- **WHEN** a local stdio server is started with the opt-in flag and explicitly configured existing archive and repository
- **THEN** its discovery MUST append exactly the separate read-only navigation tool without changing the ordinary selected tools

#### Scenario: Missing explicit authority
- **WHEN** the local navigation opt-in lacks an explicit archive or repo, lacks an existing archive, or requests a project root or worktree start
- **THEN** the server MUST refuse the opt-in rather than infer or initialize authority

### Requirement: Exact typed navigation of one held publication
The tool MUST accept only `{atRevision,request}` for the configured repo and six existing typed navigation operations. It MUST validate the exact current revision on one held published read view and retain existing operation limits and SDK semantics. It MUST refuse invalid input and stale or unpublished authority without fallback. It MUST NOT accept alternate repo, DB, project path, checkout, source or historical revision selection.

#### Scenario: An exact valid published request
- **WHEN** an opted-in caller supplies the exact current revision and a valid `bfs`, `dfs`, `path`, `hierarchy`, `callGraph` or `usages` object
- **THEN** the tool MUST return the corresponding existing SDK result at that held revision, including normal missing-ID behavior and without foreign endpoints

#### Scenario: Invalid typed input or stale publication
- **WHEN** the revision is absent, blank, control-containing, over 4096 UTF-8 bytes or stale, the configured repo is unknown or unpublished, or either request object has unknown fields, wrong types, invalid nulls, positional options or violated operation bounds
- **THEN** the tool MUST refuse, including invalid call-graph depth for a missing ID, without selecting another repo or publishing an index

#### Scenario: Decoded arguments
- **WHEN** the official MCP SDK supplies decoded arguments as a map
- **THEN** validity MUST be determined from that object and its bounded compact representation, without asserting detection of raw duplicate JSON keys lost in transport decoding

### Requirement: Bounded local output and worker admission
The tool MUST preserve SDK graph, traversal and reply bounds, with compact JSON text at most 512 KiB before return. It MUST retain the SDK result envelope and honest partial/truncated semantics. It MUST use existing bounded read admission and reset cancellable SQLite progress handling on exit. A cancelled operation MUST retain its slot until the worker exits, without retry or an immediate Rust-walk interruption promise.

#### Scenario: A bounded response
- **WHEN** the existing SDK returns a bounded navigation result
- **THEN** the tool MUST return one complete compact JSON text item containing `repo`, `revision`, `partial` and `result`, preserving nulls, evidence and truncated signals without source bodies

#### Scenario: Invalid size or exceeded bounds
- **WHEN** decoded compact input exceeds 2 MiB, a required graph or operation bound is exceeded, or the complete response exceeds its text or SDK reply limit
- **THEN** the tool MUST refuse rather than emit partial JSON, a guessed result or a successful completeness claim

#### Scenario: Cancelled admitted read
- **WHEN** an admitted navigation operation is cancelled while SQLite or bounded Rust traversal work remains active
- **THEN** existing cancellation and admission discipline MUST hold, resetting the SQLite progress handler on exit and retaining the occupied slot until actual worker exit, without retry

### Requirement: Preserve ordinary and remote MCP authority
The local opt-in MUST NOT change the ordinary CLI's typed navigation contract, default/all/adaptive MCP tools, existing catalog or authorization, installer, daemon, HTTP or connect forwarding grants. The feature MUST NOT expose the navigation tool through a server started without the explicit local stdio grant. Existing local and remote tools MUST retain their prior behavior.

#### Scenario: Ordinary and remote discovery
- **WHEN** a client discovers or attempts to call tools without the explicit local stdio navigation grant, including through HTTP or connect forwarding to a server without that grant
- **THEN** navigation MUST not be advertised and a call to it MUST be refused, with existing discovery and authorization unchanged
