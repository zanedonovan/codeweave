## ADDED Requirements

### Requirement: Resolve source-bound module-local Vuex commits

The indexer SHALL represent a literal, module-local Vuex action-context commit to a unique callable mutation as possible handler dispatch when the exported module explicitly binds its actions and mutations to unambiguous inline or same-file local constant object literals. It MUST NOT assert installed registration or runtime execution merely from that export.

#### Scenario: Recover a commit and preserve the original store functions

- **WHEN** the pinned `vue-store-extraction.test.ts` store fixture exports `{namespaced:true,state,mutations,actions}` and `logout({commit})` invokes `commit('SET_TOKEN','')`
- **THEN** the graph SHALL link `logout` to this module's `SET_TOKEN` with source-qualified possible Vuex handler evidence
- **AND** `login` SHALL still have a direct call edge to the imported `persistToken`; the existing eight named functions `login, logout, SET_TOKEN, fetchMenu, setName, upperName, getList, pushItem` SHALL remain discoverable.

#### Scenario: Refuse unsafe context or collection joins

- **WHEN** the receiver is foreign or shadowed, a root option is present, the collection escapes, or a duplicate/dynamic key makes the candidate ambiguous
- **THEN** the indexer MUST NOT emit the corresponding module-local handler edge
- **AND** a same-spelled mutation in another module MUST NOT supply a fallback target.

#### Scenario: Do not invent a store registration or override compiler evidence

- **WHEN** a caller imports a missing store, a file contains only a private commands object, or SCIP already owns the relevant source document
- **THEN** the local collection resolver MUST NOT use similar names to invent a cross-file dispatch or augment the authoritative document
- **AND** in the pinned plain-object fixture the exported `run` SHALL remain visible without publishing `doThing` or `doOther` as store functions.
