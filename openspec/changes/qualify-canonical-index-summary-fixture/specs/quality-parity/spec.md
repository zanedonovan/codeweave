## ADDED Requirements

### Requirement: Index summary fixture uses public checkout selection

The archive replacement index summary test MUST prepare the checkout through the same canonical root selection as the public index command, without relaxing identity checks.

#### Scenario: Explicit request has a symlinked ancestor

- **WHEN** a private temporary checkout is addressed through a symlinked parent
- **THEN** the public root-selection guard resolves the physical checkout before indexing. The original held writer, substituted archive refusal, unrelated marker preservation and restoration checks MUST remain.
