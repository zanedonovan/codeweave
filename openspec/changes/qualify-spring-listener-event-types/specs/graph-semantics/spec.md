## ADDED Requirements
### Requirement: Qualify Spring application listener payloads by declaration form
The graph SHALL distinguish generic legacy Spring ApplicationListener<E> declarations requiring an ApplicationEvent subtype from annotation-based @EventListener declarations accepting plain payload objects.
#### Scenario: Explicit unique ApplicationEvent subtype
- **WHEN** a publisher creates an event whose unique local class hierarchy reaches Spring's canonical ApplicationEvent and a unique public concrete instance void onApplicationEvent signature implements ApplicationListener for that exact payload
- **THEN** the graph MAY link the publication to that method as possible dispatch, retaining source evidence and without claiming delivery or bean registration.
#### Scenario: Invalid generic argument and unproved subtype
- **WHEN** the payload is a plain class, has an unresolved or ambiguous parent, is shadowed, or its inheritance evidence is compiler-owned
- **THEN** the legacy listener relationship SHALL be absent on a fresh index and after synchronization; an independently qualified annotation-based listener SHALL NOT be removed merely because its payload is a POJO.
#### Scenario: Source changes affecting one legacy listener
- **WHEN** an event declaration is changed or deleted and subsequently restored
- **THEN** the affected legacy registration candidate SHALL retract and reappear exactly as on a fresh index, and unrelated source declarations SHALL retain their identity.
