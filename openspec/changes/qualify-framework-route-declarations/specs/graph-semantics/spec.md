## ADDED Requirements
### Requirement: Explicit route-fragment observations
A caller selecting a supported framework convention for bounded local source SHALL receive only syntax/path-derived observations with source identity; unresolved names MUST NOT be promoted to cross-file targets or observed runtime registration.

#### Scenario: An unbound decorator is not a registered route
- **WHEN** a caller explicitly inspects a Python function decorated with a literal router method without an actual FastAPI import or router
- **THEN** the fragment inspection may report the route and handler spelling, but ordinary indexing does not publish an authenticated framework edge.

#### Scenario: Source examples are not declarations
- **WHEN** the Python source contains a route inside a comment or docstring, a dynamic expression instead of a literal path, or malformed syntax
- **THEN** that text supplies no route-fragment candidate.

### Requirement: Provenance of default Astro file routes
The indexer SHALL distinguish default Astro file-route conventions in an explicitly identified project from arbitrary pages directories, without claiming verified deployment.

#### Scenario: Two projects using the same directory name
- **WHEN** sibling packages contain src/pages files but only one directly declares Astro
- **THEN** ordinary route navigation identifies the qualifying file with its own package, never the sibling or an unrelated handler.

#### Scenario: Framework evidence disappears
- **WHEN** the qualifying package ceases declaring Astro or supplies unsupported routing configuration
- **THEN** a subsequent full index retracts stale conventional route nodes without executing configuration.
