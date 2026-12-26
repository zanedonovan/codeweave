## ADDED Requirements

### Requirement: Optional descriptor workflow context validity

The optional descriptor QA workflow SHALL resolve runner-local paths only at documented permitted GitHub workflow contexts. Every consuming step SHALL receive the same fixed private path, including early-failure terminal and diagnostic upload steps regardless of selection outcome.

#### Scenario: Before a runner exists
- **WHEN** the workflow defines its job-level settings
- **THEN** it SHALL NOT reference runner-local context from job env

#### Scenario: Early acquisition refusal
- **WHEN** selection or artifact acquisition fails
- **THEN** the always-run refusal and upload steps SHALL still address the same runner-local evidence directory without depending on preceding step environment setup
