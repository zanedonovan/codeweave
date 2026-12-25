## ADDED Requirements
### Requirement: Explicit CFScript named-import receiver navigation
The graph MUST resolve a supported unqualified declared receiver through a unique direct named dotted import only when complete source and admitted target evidence agree.
#### Scenario: Explicit named import with exact receiver declaration
- **WHEN** an ordinary native CFScript component is preceded by unique direct named imports and a straight-line receiver is constructed from or explicitly typed as an exact imported name
- **THEN** its compatible unique accessible member in the exact admitted component is navigable at the original call coordinate with a named-import basis, not runtime verification.
#### Scenario: Ambiguity, unsupported source, or changed import
- **WHEN** imports are unsupported or ambiguous, the target/path or caller is unproved, a local competitor exists, SCIP covers an endpoint, or the explicit import is withdrawn
- **THEN** import-specific links MUST abstain and stale links MUST retract; independent existing local and qualified receiver profiles remain intact.
