## ADDED Requirements

### Requirement: C-only guard normalization uses a new logical directive boundary

The bounded C guard collector MUST distinguish a new directive-start candidate from a physical first hash within a continued preprocessing line. It MUST NOT erase real admitted declarations on the basis of macro replacement tokens or a spliced comment decoy.

#### Scenario: Continued object-like macro replacement
- **WHEN** a physical `#ifdef __cplusplus` token sequence is within a continued object-like macro replacement rather than a new directive
- **THEN** the C-family guard normalization SHALL leave the following ordinary live declaration and its natural raw coordinates intact. Existing directive-based annotation protection is unchanged.

#### Scenario: Genuine and uncertain conditional source
- **WHEN** a genuine standalone bounded C++-only guard appears, or a compound/continued/nested conditional is outside the existing bounded masking shape
- **THEN** retain the prior supported standalone masking and conservative abstention for uncertain shapes, without evaluating defines, executing macros, or fabricating declarations.
