## ADDED Requirements

### Requirement: Resolve explicit PHP callback source values through an anchored local load

The indexer SHALL publish a heuristic reference only for an exact raw function_ref in a direct bare global usort string callback with the declared parameter and provider shape, joined to the existing admitted source-local require_once import. It MUST NOT synthesize a call, infer autoload or runtime dispatch, or alter the raw extractor contract.

#### Scenario: An exact explicit source anchor and callback value

- **WHEN** a clean initial direct require_once joins an admitted distinct PHP file and the exact callback token, caller, provider declaration and signature are unique under the bounded source profile
- **THEN** the existing file import is preserved and an exact reference with fnRef, raw identity and runtimeVerified false is published at the observed quote position, not a runtime call.

#### Scenario: Unproved or disabled callback authority

- **WHEN** an include or declaration is missing, noneligible, ambiguous, conditional, nested, covered by SCIP, or the value setting disables references, or the bounded admitted census is uncertain
- **THEN** the new callback relation SHALL be withheld and no alternative source file or invocation SHALL be inferred; existing independent imports and raw extraction behavior are unchanged.

#### Scenario: Incremental source or configuration change

- **WHEN** the declared source target, exact call, comparator or value setting changes or is removed
- **THEN** full publication SHALL retract or replace the derived relation and agree with a fresh index, while an unchanged repeated observation remains a no-op.
