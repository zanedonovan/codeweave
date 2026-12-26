## ADDED Requirements

### Requirement: Declared Python flat-module repeated occurrence verification

Verification of the existing declared flat-module packaging source profile MUST preserve distinct admitted statement sites without promoting unsupported import forms or guessing targets. This verification MUST NOT change production behavior, raw parity accounting or coverage grouping.

#### Scenario: Explicit alias and repeated import of a declared module

- **WHEN** a declared module directly imports valid explicit items from two other declared modules and imports one target in separate statements
- **THEN** verify all exact supported statement relationships and raw value/alias sites, public file dependents, and conservative refusal of duplicate local aliases, unrelated namesakes, self, bare, undeclared and nested imports.

#### Scenario: Manifest-only withdrawal of one target

- **WHEN** the manifest ceases to declare one target while all source bytes and other declarations remain unchanged
- **THEN** verify only that target's source certificate retracts with zero extraction, unrelated raw and graph evidence remains unchanged, fresh publication agrees, and restoration/no-op preserve the exact admitted snapshot.
