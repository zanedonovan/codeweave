## ADDED Requirements

### Requirement: Snapshot file paths use scoped component semantics

The file listing SHALL interpret root aliases and normalized relative subtrees in the selected indexed repository only. It MUST reject parent traversal and host drive or network paths instead of widening to a global search or reading a filesystem.

#### Scenario: An agent lists a Windows-style subtree
- **WHEN** a caller requests a normalized prefix in a repository with a sibling sharing a string prefix
- **THEN** the flat, grouped or tree result contains only that exact file or its descendant path components

#### Scenario: A client requests the repository root or tries to escape it
- **WHEN** the prefix is empty, dot or slash-only
- **THEN** the result covers the selected repository; a prefix containing a parent component, host drive or UNC authority instead returns an explicit error

### Requirement: Navigation preserves distinct same-name definitions

For callers, callees and impact, an ambiguous symbol SHALL retain separately rooted graph results without combining neighbors by display name. Work and output MUST stay bounded, and omitted roots/neighbors MUST be marked.

#### Scenario: Different applications declare the same symbol
- **WHEN** their indexed graph edges point to different callers
- **THEN** each group identifies its own root and includes only edges reachable from that root; a matching file restricts to that definition

#### Scenario: A file qualifier has no matching definition
- **WHEN** a caller supplies a file filter that matches no definition
- **THEN** no unqualified search is silently substituted
