## ADDED Requirements

### Requirement: Resolve exact indexed Python regular-package function qualifiers

After existing exact and suffix qualified-name lookups miss, a dotted Python package module and function query SHALL qualify only a unique top-level function in the exact repository-root-relative Python module under a complete indexed regular-package marker chain. Qualification SHALL use the already selected published view, preserve file/line filters, and MUST NOT read checkout source or guess package import execution.

#### Scenario: Same-named functions in two indexed packages

- **WHEN** pkg/handlers.py and other/handlers.py each define persist under their own indexed __init__.py package and an agent asks pkg.handlers.persist
- **THEN** node, callers, callees and impact resolve only the exact pkg function and its existing graph; no new edges or runtime claim are created.

#### Scenario: Ineligible package paths or nested function

- **WHEN** the qualifier is reversed, missing a regular package marker, a namespace or unproved src layout, competing with an admitted package/module/stub, refers to a nested/class member without the owner, violates a file or line hint, or is not uniquely attributable
- **THEN** the new fallback MUST NOT select a different module or declaration.

#### Scenario: Existing exact qualified declaration has precedence

- **WHEN** an existing exact or suffix qualified symbol is eligible under the supplied file and line filters
- **THEN** that existing behavior SHALL remain unchanged; the Python package fallback is considered only after the previous lookups return no result.
