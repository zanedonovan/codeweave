## ADDED Requirements

### Requirement: Tracked verification input closure
Native verification SHALL require tracked, repository-relative source fixtures for compile-time Rust includes and declared bundled replay inputs before compilation, without replacing or weakening the dependent tests.

#### Scenario: Missing tracked fixture in a clean checkout
- **WHEN** a required fixture is absent from the source snapshot or materialized checkout
- **THEN** native preflight MUST fail with the input path even when an untracked local file could otherwise satisfy compilation.

#### Scenario: Restored fixture inputs
- **WHEN** all required authored inputs are restored
- **THEN** the existing native test and replay entry points MUST retain their original fixture contents and assertions; preflight alone does not establish a successful runtime test or replay.
