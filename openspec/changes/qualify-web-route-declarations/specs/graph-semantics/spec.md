## ADDED Requirements
### Requirement: Explicit web framework syntax inspection
The SDK SHALL expose bounded framework-specific syntax candidates without registering endpoints.
#### Scenario: An unbound fragment names a handler
- **WHEN** a caller explicitly inspects Express, Nest or React Router syntax containing a supported literal declaration
- **THEN** it receives a candidate at the original location, with source references when present, not proof of handler execution, installation or deployment.
#### Scenario: A comment resembles a route
- **WHEN** text occurs only in a comment, in an unsupported language, or in a similarly named config file
- **THEN** no route is constructed from that text.
### Requirement: Bound TypeScript web route navigation
The published graph SHALL distinguish an imported declaration from a name match, and respect compiler ownership.
#### Scenario: Aliased real controller or data-router site
- **WHEN** supported concrete class/method decorators resolve to the proper Nest HTTP imports, or a supported React Router factory binds a static route object to a component
- **THEN** the graph records source navigation with provenance, not execution or actual routing at runtime.
#### Scenario: False or removed evidence
- **WHEN** an import is type-only, shadowed, from the wrong package, removed on warm reindex, or a dynamic object can override the intended component
- **THEN** no source-qualified link survives on spelling alone.
#### Scenario: An additional decorator can replace a method or its metadata
- **WHEN** a supported literal HTTP annotation competes with another decorator on the class or method, including a dynamic HTTP path
- **THEN** the indexed graph SHALL abstain rather than choosing a literal match; explicit syntax inspection remains candidate-only.
