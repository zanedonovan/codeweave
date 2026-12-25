## ADDED Requirements

### Requirement: Typed local graph inspection

The existing local navigation CLI and explicitly granted stdio MCP tool SHALL additionally admit `context`, `ancestors`, `children`, `dependencies`, `dependents`, `cycles`, `unreferenced`, and `metrics`. This extends the prior six-operation set without changing its other contracts. Both transports MUST use the same strict operation-specific request model and delegate these eight operations to existing local graph inspection on one held published view.

#### Scenario: Exact inspection operations

- **WHEN** a caller supplies a valid context, ancestors, children or metrics request with an exact node ID, dependencies or dependents with an exact repository-relative path, or cycles with no extra fields
- **THEN** the CLI and opted-in MCP return the corresponding existing inspection result with unchanged fields and graph evidence, without inferring names, paths or additional relationships

#### Scenario: Unreferenced kind selection

- **WHEN** an unreferenced request omits kinds, supplies a valid bounded array, or supplies an explicit empty array
- **THEN** omission selects function, method and class, a valid supplied array selects exactly its kinds, and an empty array selects none; the result retains the SDK's not-proof-of-dead-code meaning

#### Scenario: Unknown or malformed fields and exact missing identities

- **WHEN** an inspection request contains unknown or extra fields, an invalid or over-4096-byte ID or path, absolute or colon/backslash-containing paths, empty/dot/parent segments, invalid null or wrong field type, more than 64 kinds or any empty, control-containing or over-128-byte kind, or names a missing node or file
- **THEN** the transport refuses without selecting a substitute or fabricating a result; direct CLI decoding also preserves duplicate-key rejection

### Requirement: Honest bounded inspection on existing local authority

The eight added variants MUST preserve the existing `{repo,revision,partial,result}` envelope, SDK result semantics, 2 MiB request limit, 512 KiB complete response limit, graph bounds and cancellation discipline. They MUST NOT imply runtime reachability, exhaustive cycles, completeness or dead-code proof. They MUST NOT change graph publication, retained-source access, default tool discovery, remote access or local authority.

#### Scenario: Qualified partial or bounded evidence

- **WHEN** the held graph has diagnostic partial evidence, the SDK reports truncated cycle witnesses, or an operation exceeds a load or reply bound
- **THEN** bounded results preserve the SDK's markers, and limit refusals emit no successful partial JSON or invented evidence

#### Scenario: Scoped revision and grant

- **WHEN** expected CLI revision differs from the current view, MCP atRevision is missing or stale, archive/repo authority is invalid, or the caller lacks the explicit local stdio navigation grant
- **THEN** the transport refuses under the existing rules, with no alternate revision, path, repository, archive initialization or new discovery through HTTP/connect
