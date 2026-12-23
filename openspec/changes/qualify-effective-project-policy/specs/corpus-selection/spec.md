## ADDED Requirements
### Requirement: Inspect and apply the same bounded normalized source policy
The scanner and explicit local inspector SHALL agree on the effective ordered include/exclude lists and single-suffix language mappings. Invalid or ambiguous input MUST fail without broadening selection or publication. Missing configuration SHALL use defaults; an unsafe leaf is not missing.
#### Scenario: Config-only edit
- **WHEN** a caller changes a valid extension override or include/exclude list and synchronizes a checkout
- **THEN** the new file-language projection agrees with a fresh index, while a previously pinned reader keeps its earlier revision.
#### Scenario: Unsupported or ambiguous input
- **WHEN** a setting has the wrong type, a mapping is unsupported, conflicting normalized extension keys occur, or the selected config is not a bounded ordinary single-link leaf
- **THEN** inspection and full sync fail without silently discarding that policy, disclosing source or changing the previous graph.
#### Scenario: Checkout scope
- **WHEN** an explicit supported override for a header competes with the normal header detector or an exclusion
- **THEN** it supersedes language detection only, never resurrecting excluded files or granting read-through from a different checkout.
#### Scenario: Repository selector is optional, policy validity is not
- **WHEN** a caller resolves a repository ID by checkout path or by an already-held checkout directory
- **THEN** a genuinely missing config or a valid config without an ID returns no ID; an existing symlink (including a dangling symlink) returns an error, not an absent ID, without opening its target.
- **WHEN** a caller supplies the repo ID explicitly but the configuration is unsafe
- **THEN** full indexing still fails without changing the last published graph. Replacing the link with valid regular configuration permits publication.
