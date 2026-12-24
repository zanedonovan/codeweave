## ADDED Requirements

### Requirement: Preserve staged local Git hook identity
A local Git hook editor SHALL retain the already opened staging descriptor and validate its exact named regular-file identity and bytes immediately before publication. Cleanup SHALL remove only a still-identical owned stage, never a substituted unrelated file.

#### Scenario: An external interleaving substitutes the temporary name
- **WHEN** a staged hook's named inode no longer matches the held prepared file before the destination is renamed or linked
- **THEN** publication SHALL refuse, existing destination bytes SHALL be retained, and error cleanup SHALL NOT unlink the substitute.
