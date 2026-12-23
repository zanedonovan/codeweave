## ADDED Requirements
### Requirement: Source-qualified local dependency navigation
The indexer SHALL distinguish declared source dependencies from coincidental names. A loader or compiler feature MUST NOT be inferred from a matching filename alone.

#### Scenario: Explicit relative import
- **WHEN** an indexed Dart unit directly imports a local library by literal relative path and uses a uniquely declared visible mixin or class from it
- **THEN** the graph may link to the admitted library and declaration at the observed source site, without choosing a same-named external or unrelated type.

#### Scenario: Ruby source file vs unresolved load-path import
- **WHEN** Ruby source contains a literal unqualified require_relative and its exact local file is admitted
- **THEN** a source-navigation dependency may identify that file; nonliteral, explicit foreign receiver, ambiguous choices and a bare require with no explicit search origin do not establish that dependency.

#### Scenario: Source ownership changes
- **WHEN** a proved import, destination or relevant source declaration changes or is removed
- **THEN** warm and independently fresh graphs agree on the new target or its absence; compiler ownership of either endpoint suppresses guessed fallback.

#### Scenario: Extraction and language capabilities
- **WHEN** a tool inspects an import, type declaration or supported language without a target project
- **THEN** return source facts and actual native capabilities only, without treating a grammar handle, accepted spelling or unbound behaviour name as evidence that code executes.

#### Scenario: Explicit Delphi form resource
- **WHEN** a unit declares its own filename's module name and an unambiguous direct `{$R *.dfm}` and the matching sibling form text is indexed
- **THEN** a source-only file dependency may identify that sibling; a different directory, module mismatch, ambiguous spelling, conditional directive or missing resource must not supply a substitute.
