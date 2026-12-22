## ADDED Requirements

### Requirement: Inspect an explicitly supplied client profile without changing it
The local CLI SHALL report supported Codex, Antigravity and Pi configuration locations and the presence of the exact scoped entry without modifying the filesystem. It MUST NOT launch clients, execute hooks, modify agent instructions, auto-allow tools or install into an inferred profile.

#### Scenario: An Antigravity profile has both candidate locations
- **WHEN** an explicit profile contains a unified configuration or its migration marker
- **THEN** discovery SHALL identify the unified config as the preferred target and SHALL leave both it and the legacy file untouched.

#### Scenario: Safely distinguish configured and conflicting entries
- **WHEN** the expected binary, DB and repo configuration are compared to an existing managed name
- **THEN** an exact match SHALL be distinguished from absence or a conflict without changing or printing unrelated settings.

### Requirement: Truthfully measure original installer bodies
The verifier SHALL measure complete selected original Codex and Antigravity contracts plus registry cases using fixed source and real candidate actions. Skipped assertions, unsafe original behaviors and unrelated Pi controls MUST NOT be credited as equivalent passing bodies.

#### Scenario: A product retains a conflicting profile entry rather than overwriting it
- **WHEN** an original expects replacement but the candidate rejects the operation
- **THEN** the raw incompatibility SHALL remain explicit and preservation of the untouched entry SHALL be verified independently.

### Requirement: Prepare just one explicit client directory
The CLI SHALL offer a separate, opt-in action for preparing only the fixed parent directory of one chosen client under a supplied profile root. Without explicit apply it MUST NOT write. Applied creation MUST use private permissions and directory-relative no-follow traversal; it SHALL NOT create the client configuration, enable tools, edit instructions, invoke a client, or alter existing directory permissions.

#### Scenario: An empty profile needs a first MCP configuration
- **WHEN** the user previews, then applies, preparation for one explicitly identified client
- **THEN** only that client's missing parent directories are created, and installing an entry still requires the separate explicit install action.
