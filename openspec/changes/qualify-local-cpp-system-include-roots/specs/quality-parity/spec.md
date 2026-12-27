## ADDED Requirements

### Requirement: Held C-family explicit local system header navigation
The native indexer MUST derive static literal include relationships for the newly admitted non-aliased project-local `-isystem` profile only from its existing held compilation-database and indexed header authority.

#### Scenario: Explicit local system search order
- **WHEN** a recognized C-family translation unit declares bounded ordinary and local system directories with distinct held identities
- **THEN** the search MUST consider its existing source sibling and quote-only paths as applicable, the ordered normal paths, then the ordered local system paths without using compiler or host discovery.

#### Scenario: Opaque or ambiguous roots
- **WHEN** directory identity is unproved, crosses an existing ordinary/system role, or duplicates another local system identity
- **THEN** the newly extended translation unit MUST abstain rather than guess compiler reordering.
- **AND WHEN** an opaque system root precedes a later local system candidate, the search MUST NOT infer its absence. A new mixed opaque/local-system search with explicit ordinary roots MUST abstain; the legacy external-only ordinary policy MUST remain unchanged.

#### Scenario: Existing indexed authority
- **WHEN** an earlier literal candidate is blocked, omitted, linked or not a valid single-link indexed header
- **THEN** the indexer MUST preserve the existing no-fallback and SCIP publication rules. Raw extraction MUST remain unchanged.
