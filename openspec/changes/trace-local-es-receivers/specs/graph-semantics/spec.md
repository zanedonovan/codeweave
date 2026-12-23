## ADDED Requirements
### Requirement: Scope-authenticated local class methods
The index MUST NOT choose a JS/TS instance or static member solely by its bare name.
#### Scenario: Constructor and typed formal
- **WHEN** a supported local const is initialized by a unique class, or a supported TypeScript parameter refers to that class
- **THEN** its compatible niladic call navigates to the declared method of that class, without asserting a runtime dispatch for a structural parameter.
#### Scenario: Shadow, authority or mutation
- **WHEN** the binding or a same-named declaration is ambiguous, mutated or compiler-owned
- **THEN** unsupported heuristic navigation is withheld; certified partial edits do not read unrelated dirty source or retain stale links.
### Requirement: Pinned disambiguation measurements
Paired reporting MUST distinguish prior parameterized body rows from newly selected sites.
#### Scenario: Three genuine same-name source projects
- **WHEN** the TypeScript and two C++ same-name source fixtures run alongside 29 previous rows
- **THEN** their literal outcomes are reported separately from author-created counterexamples and do not imply execution of mocked resolver-helper tests.
#### Scenario: Explicit two-method dispatcher and named singleton import
- **WHEN** a supported class method constructs a source-proven local or explicitly imported class, or the receiver is a directly exported const initialized by that class
- **THEN** the compatible niladic declared method is navigable; an unverified export, different class, prototype mutation, or compiler-owned source does not authorize a namesake.
