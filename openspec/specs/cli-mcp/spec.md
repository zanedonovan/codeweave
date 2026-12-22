# CLI and MCP

## Purpose
Offer the same self-hosted index to human operators and agent clients without expanding read authority or changing a client's established output format.

## Requirements

### Requirement: Explicit local compatibility profile
The native CLI SHALL retain its JSON envelope. Local macOS/Linux `node`, `query` and `affected` SHALL select upstream-style behavior only with an explicit bound checkout. Any checkout read-through MUST verify the actual bytes against the recorded file digest.

#### Scenario: Requested file has changed since indexing
- **WHEN** an operator requests an unretained body from a changed file using the explicit checkout profile
- **THEN** the CLI refuses to show that body rather than associating new bytes with an old revision.

#### Scenario: Ranked machine output
- **WHEN** the user runs `query -p <bound-root> <query> --json`
- **THEN** it returns scored node records without treating score as a percentage; the default CLI remains versioned JSON.

### Requirement: Scoped read-only agent protocol
The official Rust MCP SDK transport SHALL honor the configured tool allowlist on both listing and calling. Default discovery SHALL expose explore only. A shared HTTP service MUST authenticate reads, and MUST NOT provide write operations or caller-selected host filesystem reads.

#### Scenario: Hidden tool or arbitrary checkout
- **WHEN** an agent names an unlisted tool or supplies a path outside the configured context
- **THEN** the request cannot elevate its privileges or read that source.

#### Scenario: Shared trust boundary
- **WHEN** two groups require mutually isolated repository visibility
- **THEN** operators use separate databases and service credentials, not a presumed per-repository ACL inside a shared database.
