## ADDED Requirements

### Requirement: Explicit imported Java static callback value navigation

Normal Java indexing SHALL publish a heuristic reference for an exact admitted imported static method-reference value only when a unique directly declared provider, compatible bounded functional-interface context, and same conventional project main source set are proved. Preserve function-reference identity, exact site, runtimeVerified false and classpathVerified false. Do not synthesize calls.

#### Scenario: Explicit unique imported static declaration

- **WHEN** a proved direct ordinary Java method-reference value has an explicit local provider import and exact static void(int) IntConsumer or static void() Runnable context
- **THEN** publish the exact callback-value reference with source provenance and preserve existing ordinary graph behavior.

#### Scenario: Ambiguous or unproved imported binding

- **WHEN** a provider, type name, functional-interface context, signature, declaration anchor or source-set boundary is absent, competing, shadowed, covered or unsupported
- **THEN** withhold the new reference without guessing classpath, inherited methods, conversions or runtime invocation.

#### Scenario: Value-reference policy or unproved declaration census

- **WHEN** value-reference navigation is disabled or admitted declarations cannot be reliably enumerated because of unsupported, malformed or pre-lexically escaped source
- **THEN** withhold the new imported callback reference; retain existing independent extraction and call semantics.

#### Scenario: Import or provider changes

- **WHEN** normal indexing observes a changed import, deleted provider or invalidated declaration authority
- **THEN** retract or retarget affected callback references consistently with a fresh normal index.
