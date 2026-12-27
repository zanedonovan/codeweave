## ADDED Requirements

### Requirement: Declared Nest route mounts with direct class-provider metadata

The existing pinned and source-qualified Nest RouterModule navigation MUST recognize a bounded literal list of direct class providers and exports restricted to those same admitted providers, without modeling actual runtime injection, changing bare route identities, or relaxing mount authority.

#### Scenario: An ordinary root or feature module declares class providers

- **WHEN** an otherwise qualified module contains literal identifier arrays of unique exact same-package source-owned class providers with the supported imported niladic @Injectable declaration, and optional exports naming a unique subset of those providers
- **THEN** preserve that module's existing qualified controller/mount claims, route/handler identities, exact source coordinates and runtime-unverified mount metadata. Import aliases must resolve to the original direct class identity.

#### Scenario: Class-provider authority is incomplete or conflicting

- **WHEN** a provider/export item is unresolved, duplicate by source identity, a type-only or foreign/omitted/compiler-owned class, a sparse or dynamic list, a custom or factory provider, an unproved decorator, or an export not among the admitted providers
- **THEN** withhold the affected module's additional mount claims; preserve independently supported module navigation. Do not infer DI tokens or broaden any other routing contract.

#### Scenario: Reindexing changed support

- **WHEN** an existing index is refreshed or source metadata changes
- **THEN** rederive the qualified mount hints, match a fresh index, and preserve raw extraction and bare route/handler identity; keep no-op behavior when the evidence is unchanged.
