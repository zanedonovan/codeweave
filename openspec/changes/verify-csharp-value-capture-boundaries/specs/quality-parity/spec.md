## ADDED Requirements

### Requirement: Public C# lexical value capture verification

A separate verification tranche SHALL check ordinary and generated path extraction through both public raw and index extraction APIs without changing extraction policy or using candidate edges as evidence of invocation.

#### Scenario: Exact lexical candidate and storage distinction
- **WHEN** a real source fixture contains repeated method-group values and a same-name parameter-storage assignment with a competing declared method
- **THEN** verification MUST require the exact candidate owner and UTF-16 occurrence, retain ordinary calls, and reject a fabricated storage callback.

#### Scenario: Generated filename and constant scope boundaries
- **WHEN** the same source is extracted under recognized generated filenames or the sole constant target is shadowed
- **THEN** verification MUST preserve ordinary facts while testing the existing generated-candidate suppression or conservative lexical shadow boundary.
