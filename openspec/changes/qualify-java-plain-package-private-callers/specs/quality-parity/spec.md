## ADDED Requirements

### Requirement: Plain caller visibility does not weaken qualified imported-parameter authority
An exact top-level Java caller class or direct method with absent modifier container MUST NOT contribute an imported unqualified typed-parameter source navigation relation unless the existing public target proof and the stricter caller filename, raw visibility, exact source owner, unique caller method, raw type/import/call and nonstatic authority all qualify.

#### Scenario: An explicitly imported public target is called from a plain package-private caller
- **WHEN** the current caller and target evidence uniquely admits the exact direct parameter, owner, raw invocation and public target signature
- **THEN** publish the existing static possible-virtual call relation at the raw source coordinate, preserving raw extraction and runtime/processor uncertainty, without requiring the caller class or method to be public.

#### Scenario: A newly admitted caller lacks authority or uses an unsupported profile
- **WHEN** the caller has an unsupported modifier container, nonmatching source filename, escaped or conflicting source, overloaded caller method, qualified parameter, constructor-field receiver, shadowed/ambiguous type, compiler-owned endpoint or nonpublic target
- **THEN** withhold the newly admitted source relation. The established public/public profiles and target proof MUST remain unchanged; no additional processor or classpath inference is permitted.
