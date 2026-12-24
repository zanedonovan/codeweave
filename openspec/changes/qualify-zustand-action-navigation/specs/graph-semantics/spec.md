## ADDED Requirements
### Requirement: Source-qualified Zustand action navigation
Codeweave MUST resolve an ordinary Zustand action relation only through a uniquely source-witnessed declared store and stable lexical binding. It MUST NOT invent a store from a matching property name or claim a runtime invocation from static analysis.
#### Scenario: An imported store action is reached via its actual getter
- **WHEN** a recognized package declares the supported Zustand dependency, an exported store comes from its actual imported creator, and a source-supported call via its imported `getState()` or immutable destructured action binding has an exact unique callable action target
- **THEN** the graph preserves the call site's possible-action navigation to that declared action, not an unrelated same-named function
#### Scenario: A store action invokes another action through its initializer getter
- **WHEN** a supported returned action uses the stable lexical creator getter to call another uniquely declared callable action of that same store
- **THEN** the graph preserves a qualified source action relationship at the observed call instead of treating a bare action name as authority
#### Scenario: Source or package authority is absent or withdrawn
- **WHEN** a dependency/import, callable member, lexical binding, source identity, supported scope or compiler authority is absent, ambiguous, unsupported or changed
- **THEN** heuristic action navigation is withheld or retracted without arbitrary fallback at the exact managed site; a warm full reconciliation agrees with a fresh index, and unsupported selective publication refuses atomically
