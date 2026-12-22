## ADDED Requirements

### Requirement: Typed Android resources do not crowd out source and mapper files
The native file selector SHALL omit standard typed Android asset directories directly below a `res` path component by default, including qualified forms, while preserving ordinary project code, non-resource XML, MyBatis mappers, and `res/raw` assets. The rule MUST apply during both initial and incremental publication.

#### Scenario: Classify a mixed Android and backend project
- **WHEN** the project contains layout, values, values-es, drawable and menu assets under an Android `res` directory together with ordinary Java, pom.xml, a mapper under resources and a raw XML payload
- **THEN** the typed asset paths are absent from the published graph; the Java file, pom, raw asset and mapper are present
- **AND** the mapper has at least one node beyond its file node.

#### Scenario: Do not hard-code an XML denial list or a broad path substring
- **WHEN** source exists outside `res`, in an unrelated directory sharing a prefix with an Android type, or inside `res/raw`
- **THEN** those paths are not excluded solely by the Android rule; explicit project exclusions and the ordinary source-support rules still apply.

#### Scenario: Explicitly restore a resource subtree and later remove it
- **WHEN** a root ignore file negates one default typed resource directory, while a sibling is not negated
- **THEN** sync publishes only the negated directory's supported files alongside ordinary files.
- **AND** an explicit project exclusion wins over that restoration; withdrawing the negation on a later sync removes previously restored entries.
