## ADDED Requirements

### Requirement: Resolve Scala constructor-proxy members only with dialect evidence
The resolver MUST distinguish true case classes from ordinary classes whose creator syntax requires Scala 3. The index SHALL not evaluate project-defined code to make this distinction.

#### Scenario: Explicit unambiguous local Scala 3
- **WHEN** a root-level Scala source has a unique concrete local plain class and an accessible matching constructor with no companion or value shadow, and an eligible unambiguous literal root build setting selects Scala 3
- **THEN** a supported constructor expression followed by a member can add a heuristic source-site edge to the declared method, labeled with its version evidence.

#### Scenario: Version, hierarchy or ownership changes
- **WHEN** metadata disappears, is unsupported, selects a different dialect or conflicts with another build input, or the target is no longer uniquely supported or is compiler-covered
- **THEN** do not infer the ordinary-class proxy edge, including after a warm re-index, without removing independent case-class or compiler evidence.
