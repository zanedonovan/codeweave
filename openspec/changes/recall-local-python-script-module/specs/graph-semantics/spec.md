## ADDED Requirements

### Requirement: Standalone Python source module recall

The resolver MUST preserve conventional and explicit relative Python module lookup. Only if it yields no candidate MAY a non-package script's unique admitted sibling module or package appear as a heuristic `possible_module_source_target` relation at the existing module import site. The relation MUST mark runtimeVerified false and MUST NOT supply new callable binding.

#### Scenario: An unused module value is imported
- **WHEN** a standalone script imports a value from a uniquely identifiable sibling module
- **THEN** file dependence navigation includes the source candidate while raw extraction and ordinary callable resolution stay unchanged.

#### Scenario: A module is ambiguous or has stronger authority
- **WHEN** conventional lookup succeeds or is ambiguous, a competing admitted suffix exists, an explicit source root owns the script, or the candidate is compiler covered
- **THEN** do not add a standalone-script candidate.

#### Scenario: The admitted module set changes
- **WHEN** a candidate is removed, added or becomes ambiguous
- **THEN** full publication MUST retract or restore the hint and agree with a fresh index.
