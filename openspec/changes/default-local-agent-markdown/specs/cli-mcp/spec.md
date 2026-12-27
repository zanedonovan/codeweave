## ADDED Requirements

### Requirement: Combined local agent profile presentation

Local stdio SHALL default to the existing Markdown presentation when the operator explicitly selects both verified checkout source and the upstream-adaptive tool surface, without supplying a response format or requesting JSON.

#### Scenario: Explicit local combined mode
- **WHEN** local stdio starts with both existing opt-in flags and the response format is not supplied
- **THEN** present existing supported graph responses in Markdown using their unchanged source authority and output bounds.

#### Scenario: Explicit format or separate mode
- **WHEN** the operator selects `--response-format json` or `--json` without an explicit format, selects only one of the source/discovery flags, or uses shared/programmatic modes
- **THEN** keep the applicable existing presentation behavior. Never change tool permissions, source retention or source freshness checks.

#### Scenario: Source drift
- **WHEN** a selected verified local source body no longer matches the held indexed digest
- **THEN** withhold it in the default Markdown presentation exactly as in the explicitly selected Markdown or JSON projection.
