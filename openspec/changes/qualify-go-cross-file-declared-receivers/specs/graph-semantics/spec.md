## ADDED Requirements

### Requirement: Declared Go cross-file receiver in a certified local package

The graph SHALL accept only a bounded same-directory, same-package cross-file receiver proof for the explicit import-free source profile, while preserving all raw call observations and existing same-file behavior.

#### Scenario: Explicit local parameter or receiver-field call
- **WHEN** a supported direct call on an exact explicitly declared parameter or receiver field has one authorized cross-file declared method, and the complete held ordinary package census, source identities and endpoint ownership agree
- **THEN** the graph SHALL expose only that declaration-level possible source relation at the natural raw site, marked heuristic and not runtime verified, without linking an unrelated package or same-name unrelated receiver.

#### Scenario: Omitted or uncertain package authority
- **WHEN** an ignored, conditional, unknown, noncanonical or differently packaged Go sibling, an ambiguous declaration or compiler-owned source makes the bounded proof uncertain
- **THEN** the graph MUST withhold or retract the cross-file relation without opening an omitted source or altering existing same-file resolution. Warm and fresh publications agree; a changed certified directory/leaf identity before publication MUST refuse the pending proof.
