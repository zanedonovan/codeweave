## ADDED Requirements
### Requirement: Explicit checkout-local OHPM package navigation
A bare OHPM package reference SHALL rely on the source's nearest valid declared package scope and explicit local dependency entry, not global path or symbol-name guessing.

#### Scenario: Explicit OHPM source owner
- **WHEN** an indexed consumer has one compatible named local file dependency and the selected package's own matching manifest declares an admitted main entry and source export
- **THEN** use the exact scoped module path for eligible imports and type references, including explicit ArkTS and ordinary TypeScript consumers.

#### Scenario: Missing, competing, unsafe or changed manifest
- **WHEN** the nearest package configuration is malformed, ambiguous, redirected, remote, outside the checkout, inaccessible, or lacks a compatible declared dependency/main/export
- **THEN** the OHPM link SHALL NOT be manufactured from a same-named package. Configuration-only edits and removals MUST invalidate stale links; a fresh index and a supported warm publication must agree.

#### Scenario: Source-owned nominal field use
- **WHEN** an unambiguous admitted field's explicit type and initializer bind the same imported declaration, and an exact source receiver call has one compatible ordinary public declaration
- **THEN** the graph may model the source-confirmed callable candidate at its actual position, not a proven runtime target.
- **WHEN** binding, visibility, arity, write, declaration or compiler evidence conflicts
- **THEN** abstain from that heuristic.

#### Scenario: Framework runtime boundary
- **WHEN** ArkUI source exposes a possible event channel, observed state use, or route registration
- **THEN** distinguish confirmed source evidence and candidate relations from runtime execution or delivery. Missing provider, state observation or route registration does not authorize an invented runtime call.

#### Scenario: Explicit named global-emitter channel
- **WHEN** a single admitted ArkTS source imports the actual default event provider and both its direct publication and subscription are traced through an exact local event-ID constructor to the same unambiguous immutable named numeric declaration
- **THEN** a possible subscription relation MAY identify the exact registration source site with unverified delivery and runtime state. No imperative call or observed callback is claimed.
- **WHEN** any provider, declaration, constructor, local binding, write, source location or compiler authority is ambiguous, or only unrelated numeric literals match
- **THEN** abstain from that possible relation.
