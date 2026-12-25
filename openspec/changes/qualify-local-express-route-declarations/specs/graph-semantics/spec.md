## ADDED Requirements
### Requirement: Bounded explicit Express declaration sites
Explicit Express inspection SHALL preserve supported short literal source references and MAY recognize a direct inline handler without inventing a declaration or target. It SHALL retain exact unescaped quoted paths beginning `/` up to 16 KiB with compact stable site IDs. Existing source and site limits SHALL remain; the complete encoded result SHALL fit 4 MiB or be refused. Other framework literal bounds SHALL remain unchanged.
#### Scenario: An inline handler uses a long literal path
- **WHEN** a caller explicitly inspects a clean supported Express call with a long literal path and inline arrow or function handler
- **THEN** it receives a candidate with the exact path label and bounded site ID, original source location and no fabricated handler reference or edge.
#### Scenario: Shared prefixes and existing short references
- **WHEN** two supported paths have a long common prefix, or a supported short literal names a handler through a terminal member
- **THEN** the complete paths retain distinct identities and existing short-site reference identity and UTF-16 coordinates remain unchanged.
#### Scenario: Unsupported syntax or exceeded bounds
- **WHEN** a route uses a dynamic, escaped, interpolated or non-absolute path, computed verb or spread, or the input or complete inspection exceeds its bound
- **THEN** unsupported sites are withheld and over-budget inspection is refused without a silently truncated result.

### Requirement: Admitted root Express source authority
Ordinary Express publication SHALL require an actually admitted bounded root package manifest and direct root JavaScript or non-declaration TypeScript source. The manifest SHALL supply one exact unambiguous Express dependency and compatible module mode. Duplicate, conflicting, dynamic or alternate package authority SHALL NOT qualify a route or change other framework manifest behavior. Nested package scanning or runtime loading SHALL NOT be inferred.
#### Scenario: Exact dependency and compatible declaration
- **WHEN** admitted root source and manifest supply an exact version triple, compatible mode and direct top-level Express factory binding
- **THEN** the source declaration may qualify for ordinary route navigation, not registration verification or execution.
#### Scenario: Unproven manifest authority
- **WHEN** the manifest is omitted, unsafe, oversized, malformed, duplicated or contradictory, uses an unsupported dependency version or resolution, or belongs to a nested package
- **THEN** no new ordinary Express authority is granted; existing unrelated framework extraction is preserved.

### Requirement: Unambiguous ordinary Express registration sites
Ordinary Express routes SHALL require a unique direct top-level const factory binding from exact CommonJS require or compatible ESM imports. They SHALL preserve the existing 1,024-byte path bound and withhold shadowed, reassigned, ambiguous, dynamic, conditional or nested registrations and unknown effects. Only a real admitted unique same-file handler MAY be linked; inline sites SHALL NOT manufacture an edge.
#### Scenario: Direct static registration
- **WHEN** an unambiguous admitted factory owns a supported top-level literal route and the handler is a uniquely bound local declaration or direct inline function
- **THEN** navigation records a source-qualified route with `registrationVerified: false`, linking only a qualified real local handler.
#### Scenario: Ambiguous binding or effect
- **WHEN** a receiver is shadowed, rebound, duplicated, computed or potentially replaced by an unsupported effect, or a route uses unsupported dynamic context, middleware or spread
- **THEN** no route is published merely because a name resembles Express syntax.
#### Scenario: CommonJS wrapper-name shadow
- **WHEN** a CommonJS top-level declaration uses any implicit wrapper binding (require, exports, module, __filename, __dirname)
- **THEN** ordinary Express qualification SHALL withhold that file’s route evidence.

### Requirement: Held route evidence and publication lifecycle
New Express evidence SHALL be derived only from admitted bounded held source and manifest bytes, rechecked before full publication or a no-op. Unproven identity SHALL withhold only the new evidence, without reading omitted bodies. Evidence SHALL retract when authority changes, with warm/fresh agreement and old pinned view preservation. Raw extraction, compiler ownership and selective publication boundaries SHALL remain unchanged.
#### Scenario: Source or manifest changes
- **WHEN** held evidence changes during scanning, authority disappears, or admitted source is omitted or moves out of scope
- **THEN** qualification SHALL abstain or abort consistently with the held-input contract, and subsequent complete publication SHALL agree with fresh indexing without changing a pinned old view.
#### Scenario: Existing graph evidence and unavailable identity
- **WHEN** other extractors or compiler-owned relations already supply evidence, or the host cannot establish the new held-name proof
- **THEN** their existing behavior remains intact, and no new Express claim bypasses source-admission, raw-cache or selective-scan rules.
#### Scenario: Root configuration or unproven identity
- **WHEN** a root TypeScript source is a declaration file, or either fixed root tsconfig.json or jsconfig.json is not provably absent, or already-read TypeScript identity does not match the admitted root/source descriptor and mount
- **THEN** withhold new route evidence, without reading those config bodies for Express proof; recheck contributing root manifest/source same-device/mount held identity and metadata-only config absence before publication or no-op.
