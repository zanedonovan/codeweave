## ADDED Requirements
### Requirement: Qualify page data and native event forwarder navigation
The graph SHALL distinguish framework-declared data or possible callback relationships from ordinary direct calls and observed runtime delivery.
#### Scenario: Explicit page data and declared local server loader
- **WHEN** a recognized SvelteKit package owns a conventional page with an explicit data prop and its only sibling server module declares an unambiguous local load export under the supported default layout
- **THEN** the graph MAY reference that exact declaration from the page, preserving its source and target evidence without asserting invocation or cross-directory flow.
#### Scenario: Unproven route ownership or competing sources
- **WHEN** package/configuration, directory ownership, direct source export, compiler authority, file uniqueness, or the prop cannot be established
- **THEN** no such relationship SHALL be published and after an input change the synchronized result SHALL agree with a fresh index.
#### Scenario: Native event forwarder with concrete SDK receiver
- **WHEN** a source-registered legacy Android module invokes a unique private current-class helper that passes the observed literal event through a proven canonical SDK emit chain
- **THEN** source navigation MAY report an already-qualified possible global subscription or callback, preserving dispatch and helper evidence without implying runtime delivery or a direct cross-language call.
#### Scenario: Unqualified event forwarding
- **WHEN** the receiver, argument identity, overload, handler or registration proof is absent, competing, compiler-owned or stale
- **THEN** the graph SHALL abstain from publishing that proposed link.
#### Scenario: Oversized synthesized mobile identifier
- **WHEN** a source-derived mobile node would exceed 384 UTF-8 bytes under the existing serialization
- **THEN** its identifier SHALL use a stable, type-prefixed bounded form with ordered field framing; short existing identities SHALL remain unchanged, and each edge SHALL still address its published endpoint after migration and reindex.
