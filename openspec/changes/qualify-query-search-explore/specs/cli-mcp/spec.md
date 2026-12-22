## ADDED Requirements

### Requirement: Resolve qualified searches without candidate starvation

Local search SHALL combine distinct filter fields by intersection, alternatives within a field by union, and preserve unknown field values as free text. Exact symbol identity SHALL take precedence over weaker evidence; generated paths SHALL NOT displace a handwritten equivalent merely because their filenames sort earlier.

#### Scenario: Explicit scope and a single result

- **WHEN** a caller requests one matching symbol and multiple earlier generated paths and a later hand-written path satisfy the same exact search
- **THEN** the hand-written definition SHALL survive the limit. Repository and explicit kind/language/path/name filters MUST apply at every retrieval stage.

#### Scenario: Bounded typo recovery

- **WHEN** exact, term and substring retrieval yield nothing for a single supported identifier
- **THEN** search MAY return nearby names within a bounded UTF-16 edit distance, SHALL prefer smaller edit distances, and MUST NOT broaden empty, short, multi-word or qualified queries across filtered-out candidates.

### Requirement: Return attributable compact explore context for qualified names

Explore SHALL recognize an Erlang module/function and arity or a Lua colon member without rewriting quoted filters, paths or URLs. A source excerpt MUST have an identifiable path, revision and line coordinates and fit the native JSON response budget.

#### Scenario: Qualified names and namesakes

- **WHEN** a requested native spelling maps to one present qualified definition alongside an unrelated same-named member
- **THEN** the correctly qualified definition SHALL be preferred; arity removal alone does not assert an overload was resolved.

#### Scenario: A whole-file class has many nearby methods

- **WHEN** a query selects a class and its methods in the six-file budget fixture
- **THEN** the compact response SHALL contain actual source body evidence with coordinates, fit its UTF-8 ceiling, and retain only edges with present endpoints. Renderer-specific Markdown text, omission markers and line-prefix toggles MUST NOT be claimed as native compatibility.
