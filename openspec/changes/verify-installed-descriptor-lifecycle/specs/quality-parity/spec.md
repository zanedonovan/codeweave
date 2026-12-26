## ADDED Requirements

### Requirement: Installed direct descriptor and live daemon verification

Verification SHALL exercise actual generated Codex, Pi and Antigravity direct descriptors against a real local daemon using only an explicit independently pinned binary and isolated synthetic profiles. The verifier SHALL refuse unrelated launch commands, changed binary bytes and unsupported descriptor shapes rather than reconstructing replacement arguments.

#### Scenario: Existing direct sessions see watcher publication
- **WHEN** the verifier installs each direct descriptor and opens default read-only MCP sessions using the exact saved launch arguments
- **THEN** each session reports the expected source and revision from the explicit archive, before and after the daemon publishes a real fixture edit, independently of unrelated working directory and ambient defaults

#### Scenario: Removal affects future descriptor lookup, not running sessions
- **WHEN** the actual installer removes the exact managed entries
- **THEN** future descriptor lookup fails closed, unrelated synthetic settings and both archive revisions remain unchanged, and already-running sessions remain usable until deliberately closed

#### Scenario: Scope and custody
- **WHEN** the verifier observes a missing, malformed, replaced or unapproved descriptor or binary
- **THEN** it refuses before launching any unapproved command; no vendor application, login, model, real user profile, original raw credit or operational-control gate modification is implied
