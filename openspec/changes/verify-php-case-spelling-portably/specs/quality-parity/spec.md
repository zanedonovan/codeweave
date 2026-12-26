## ADDED Requirements

### Requirement: Portable PHP case spelling negative controls

The PHP possible include fallback QA MUST test duplicate-case entries when supported and actual single mismatched spelling on every filesystem, with no overwrite or deletion of an aliased original.

#### Scenario: Duplicate spelling is admitted or aliases existing entry

- **WHEN** a private fixture exclusively creates a differently cased directory or file
- **THEN** assert rejection and restoration if physically distinct; otherwise require AlreadyExists, same device and inode, and sole original directory-entry spelling before continuing.

#### Scenario: Physical spelling changes on any filesystem

- **WHEN** the original is renamed using a distinct intermediate path to a mismatched physical name
- **THEN** require rejected fallback, unchanged source reference, fresh/warm agreement, and exact recovery after restoring the original spelling. Preserve the remaining safety controls.
