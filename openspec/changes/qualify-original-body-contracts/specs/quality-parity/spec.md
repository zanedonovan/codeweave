## ADDED Requirements

### Requirement: Artifact-bound completion of the selected original test bodies
The release validator SHALL execute all 335 predeclared original test bodies against the pinned reference and the matching candidate subject. It SHALL preserve the raw resolution outcome and fail on unaccounted assertions, refused inputs, absent results, or changed identities. A source-corrected exception MUST be limited to a separately verified individual assertion with compiler/source evidence, a positive repair through the public product API, and an independent negative control.

#### Scenario: An invalid reference fixture and its valid repair both lack the relationship
- **WHEN** a compiler rejects the original expression and the candidate also fails to navigate the corrected well-typed expression
- **THEN** the missing valid link SHALL block acceptance and the original body SHALL remain a raw difference.

#### Scenario: Candidate binary or measurement scope differs
- **WHEN** a runner substitutes a library probe for the CLI or changes the exact predeclared body or adapter inventory
- **THEN** the report SHALL be rejected even if the total pass counts are unchanged.

#### Scenario: An identical source is accepted by one Scala dialect but not another
- **WHEN** the exact upstream resolution test at line 4157 expects a universal constructor without a dialect declaration
- **THEN** its raw failure SHALL remain visible; only this exact assertion may be separately qualified if two pinned compilers establish the split, both public graph directions and the stored call follow a sole explicit Scala 3 setting, and Scala 2, ambiguity, removal, decoy and real case-class controls all agree.
