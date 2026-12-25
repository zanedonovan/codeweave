## ADDED Requirements

### Requirement: Multiple explicitly declared Java constructor-assigned field receivers

The graph MUST extend its bounded Java instance field profile to multiple ordinary final fields when the constructor proves a one-to-one direct assignment of matching declared type parameters.

#### Scenario: Mixed imported and qualified field types in one method
- **WHEN** each field is independently bound by one exact constructor assignment, a supported flat method directly calls multiple such receivers, and their independently qualified target members are unique
- **THEN** the graph MUST publish only the corresponding possible declaration-level target for each natural call coordinate, without guessing runtime injection or changing the raw graph.

#### Scenario: Ambiguous binding or uncertain target authority
- **WHEN** a constructor assignment, field or parameter is duplicated, missing, unmatched, shadowed or outside the supported profile
- **THEN** the graph MUST abstain rather than invent a binding; if source binding is proven but one target provider/member lacks authority, only the affected derived site MUST be withheld. Warm, fresh and restored publication must agree.
