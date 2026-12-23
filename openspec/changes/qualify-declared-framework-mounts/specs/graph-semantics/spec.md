## ADDED Requirements
### Requirement: Qualify declared framework mounts without implying runtime routing
The index SHALL distinguish a source-qualified mounted Nest path from the existing controller route and from a deployed or executed route.
#### Scenario: Explicit module chain
- **WHEN** a recognized @Module imports a literal RouterModule.register declaration, the registered class declares its controller, and the controller has an unambiguous source-bound handler
- **THEN** the local graph MAY attach the possible declared mount and its source coordinates while preserving the original controller route identity and handler relationship.
#### Scenario: Missing, competing or stale evidence
- **WHEN** decorators or relative imports are ungrounded, a decisive reference is ambiguous, unsupported or compiler-owned, or an earlier registration is removed
- **THEN** the index MUST NOT claim that mount or materialize an alleged source relation from injected names, and a new sync SHALL match a fresh index.
#### Scenario: Source-only framework conventions
- **WHEN** explicit source contains a Vapor route, SvelteKit page or Astro framework-owned expression
- **THEN** syntax-level observations SHALL NOT assert target installation or execution and SHALL NOT drop unknown path components to manufacture a concrete literal route.
#### Scenario: Cross-file Swift attributes
- **WHEN** a wrapper or metatype is mentioned in Swift source without enough evidence of its target and module
- **THEN** navigation SHALL NOT invent an authoritative reference from matching filenames or unqualified global names.
#### Scenario: Explicitly declared conventional Swift package target
- **WHEN** a recognized static SwiftPM manifest declares a conventional Sources target, two files in it contain an unambiguous in-scope wrapper declaration and a property use with that spelling or a unique local metatype argument
- **THEN** the index MAY record a scoped static reference to that declaration at the observed source range without asserting execution, cross-target membership, or the effective behavior of a third-party framework.
