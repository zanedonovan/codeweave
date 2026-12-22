## ADDED Requirements
### Requirement: Source-qualified scoped static-call boundary
Scoped publication MUST distinguish an ordinary provider declaring a static method from an eligible invocation of that static member. It MUST NOT silently omit a full-only static edge or read unselected live source.
#### Scenario: An instance caller with an unrelated static declaration
- **WHEN** a scoped edit changes a provider between static, private and public instance declarations, and only the instance receiver can bind
- **THEN** the CLI updates the selected file, rejects non-instance targets for the receiver, and yields the same facts as a fresh logical checkout.
#### Scenario: A source-bound static call becomes actionable
- **WHEN** a selected edit or import retarget joins a directly named value import, including an alias, to a unique matching public static declaration
- **THEN** the ordinary replay refuses before publication, leaving unrelated dirty files and the previously published graph intact; a subsequent full index may publish the static navigation edge.
#### Scenario: A namesake in another module
- **WHEN** a same-named static declaration exists only in another module or its primitive signature is not compatible
- **THEN** it does not, by itself, prevent an otherwise certified scoped edit.
