## ADDED Requirements

### Requirement: Scoped reference QA is not release acceptance

The candidate workflow SHALL provide an explicit read-only reference QA push route that uses the existing four native artifact producers and verified archive set, unchanged pinned reference and source-truth gates, whole-body replay and full-local inventory. Homebrew, workspace coverage and the separate strict mutation job SHALL remain skipped on this route. Raw mismatches, incomplete qualification and missing evidence MUST NOT be converted to a successful gate or authorize release publication.

#### Scenario: Explicit reference QA push

- **WHEN** a maintainer pushes a reviewed revision to the explicit reference QA branch
- **THEN** the four native jobs and archive verification run before the existing pinned raw/source and whole-body checks, followed by the full-local inventory, with the established evidence artifacts tied to that revision and attempt.

#### Scenario: Whole-body evidence reports mismatches

- **WHEN** archive verification succeeds and whole-body completes with a non-success outcome without cancellation
- **THEN** the full-local inventory still attempts its existing exact evidence checks, retains its result or failure, and no gate failure is waived.

#### Scenario: A strict tagged draft is requested

- **WHEN** an authorized manual run requests a draft for a matching version tag
- **THEN** all existing complete native, Homebrew, coverage, semantic, full-local-parity and mutation dependencies remain required in that run.
