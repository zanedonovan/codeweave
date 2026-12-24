## ADDED Requirements

### Requirement: Stable explicit Explore source sections
Explicit indexed Markdown Explore SHALL emit one source heading per displayed retained-source file group, preserving ranked order, escaped identity and snapshot citation.

#### Scenario: An indexed source section is displayed
- **WHEN** a returned group contains displayed retained indexed source
- **THEN** the path heading, source label and citation appear on one line and its fenced source follows within that section, with no separate heading that interrupts the body.

#### Scenario: Source is unavailable or omitted
- **WHEN** a group has no displayed retained source or is removed by the byte ceiling
- **THEN** it does not appear as a displayed source heading and the existing honest counts and bounds remain unchanged.
