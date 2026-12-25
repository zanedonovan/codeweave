## ADDED Requirements

### Requirement: Certified C++ literal flag declaration recovery

C++ extraction SHALL admit only a bounded, explicitly recognized four-argument literal-safe `ABSL_FLAG` at a proved declaration boundary. Recovery SHALL preserve ordinary declarations, static facts and source coordinates without inventing flag expansions or synthetic nodes. Unknown error-producing forms, malformed arguments, unsupported scopes, and unrelated syntax errors SHALL remain rejected.

#### Scenario: Literal flag declaration preceding ordinary source
- **WHEN** a proved translation-unit `ABSL_FLAG` declaration has a supported type, simple identifier, compatible literal default and complete string-literal description followed by its semicolon
- **THEN** the opaque declaration is safely normalized, the surrounding ordinary function retains its original identity and range, and no fabricated flag or macro-fragment method is emitted.

#### Scenario: Unproved or malformed flag syntax
- **WHEN** a flag declaration has the wrong argument structure, nonliteral unsupported default, unproved scope or malformed syntax, or a superficially similar unknown macro occurs
- **THEN** the new recovery does not erase it or broaden parser acceptance.

#### Scenario: Unrelated source and existing language boundaries
- **WHEN** ordinary macros, valid uppercase calls or types, comments, directives, raw strings, macro definitions, or unrelated invalid bodies, TU friend declarations or free cv-qualified functions occur
- **THEN** existing parsing decisions and original byte/line/UTF-16 coordinates remain unchanged and unrelated source errors are not hidden.
