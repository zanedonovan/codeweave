## ADDED Requirements
### Requirement: Preserve source-evidenced imports in compiler-covered files
A clean, top-level relative static ESM import from a covered file SHALL retain a source-proven file dependency if and only if a unique accepted destination can be grounded in the indexed repository, independently of other compiler-owned reference resolution.
#### Scenario: Explicit unique local import
- **WHEN** an indexed compiler-covered module has a top-level literal declaration importing a unique neighboring source
- **THEN** its file SHALL have a source-labeled imports edge at the specifier with a unique destination file, without claiming runtime execution or a compiler-reported import
#### Scenario: Unproven endpoint or dynamic use
- **WHEN** the literal is dynamic, external, ambiguous, missing, outside the repository or not owned by an ESM import declaration
- **THEN** the source bridge MUST NOT add a dependency or infer unrelated calls
### Requirement: Ground mobile syntax separately from actual native navigation
A source-inspection API SHALL distinguish mobile declaration candidates from a project-scoped native endpoint. Native call edges MUST require an actual receiver, registered module and a unique source-grounded implementation.
#### Scenario: Default or explicit legacy iOS module with a framework prefix
- **WHEN** an SDK-supported registered iOS module supplies a default class name or an explicit name beginning with RK or RCT
- **THEN** the native matching contract SHALL strip one prefix from the selected name, decline empty or competing names, and never permit name-only calls from an unverified caller
#### Scenario: Static Expo or Fabric declaration without runtime binding
- **WHEN** a caller supplies a supported literal declaration as source without a linked native target or JavaScript caller
- **THEN** any standalone declaration SHALL be reported as syntax only and no call or deployment SHALL be inferred
#### Scenario: Unknown iOS SDK prefix behavior
- **WHEN** a module depends on prefix removal but the owning package does not declare the exact SDK version whose rule has been verified
- **THEN** the project MUST abstain from that module's implementation and event bindings, retaining ambiguous owners in the census and without retracting unaffected ordinary module names
