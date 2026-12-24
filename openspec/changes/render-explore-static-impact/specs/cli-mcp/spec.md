## ADDED Requirements

### Requirement: Explicit static Explore impact locations
Explicit indexed Markdown Explore SHALL render already-authorized bounded static caller locations and test-like paths only for visible, exactly identified callable roots, preserving the provenance and location of each admitted observation.

#### Scenario: An admitted static caller chain is visible
- **WHEN** a returned visible root has a valid admitted materialized static incoming site or bounded contiguous test-like-path witness
- **THEN** the renderer displays the caller name, file, line, column and provenance, and the test-like path and hop count when present, as static evidence only, not a compiler-confirmed direct invocation, runtime coverage or execution.

#### Scenario: The evidence is incomplete or cannot fit
- **WHEN** evidence is incomplete, unqualified, malformed, its root has been omitted, or the optional evidence exceeds the output byte ceiling
- **THEN** the renderer omits unsupported evidence or explicitly states that observations are bounded or partial, without inventing target locations, inferring absence of tests, or acquiring source
- **AND** the existing final output byte ceiling and metadata/source-retention boundaries remain enforced.
