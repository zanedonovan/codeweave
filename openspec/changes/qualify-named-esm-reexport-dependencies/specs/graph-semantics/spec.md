## ADDED Requirements
### Requirement: Exact named remote ESM dependency evidence
An admitted ordinary module's source-owned named re-export SHALL identify an exact static import dependency when its existing raw reference and bounded explicit export lookup identify one compatible indexed declaration. The resolver MUST NOT use a same-file or global name guess in place of its declared remote origin.

#### Scenario: Explicit named re-export without an invoking consumer
- **WHEN** a raw file-owned named source-side imports occurrence identifies an exact ordinary literal relative remote export and existing bounded export lookup finds one eligible admitted provider declaration
- **THEN** the graph SHALL publish only static import evidence at that occurrence, even if a local declaration shares the name, and MUST NOT invent a call or change raw facts or unrelated consumers.

#### Scenario: Unproven named remote export
- **WHEN** the remote occurrence is unresolved, ambiguous, unsupported, duplicated, source-opaque, compiler-owned or its exact provider is unavailable
- **THEN** the managed site MUST abstain rather than fall back to a local or global name guess. Source-default, wildcard and namespace-star extraction remain unchanged.

#### Scenario: Source updates and ownership
- **WHEN** admitted origin or provider evidence changes, disappears or is restored, or compiler authority supersedes the source projection
- **THEN** warm and fresh publication SHALL agree and exact re-export dependencies SHALL retract or restore without modifying unrelated references or introducing invocation evidence.
