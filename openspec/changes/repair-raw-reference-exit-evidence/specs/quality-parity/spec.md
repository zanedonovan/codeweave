## ADDED Requirements

### Requirement: Authentic raw reference process evidence

The reference QA workflow SHALL retain the actual raw process log and exit record even on a nonzero exit under hosted Bash errexit, and SHALL leave the independent source-truth check fail-closed.

#### Scenario: Raw process exits nonzero

- **WHEN** the raw reference command returns a nonzero exit
- **THEN** the workflow writes its genuine status and log and exits with the same status, while the independent source-truth gate still requires completed measurement and independent recheck.
