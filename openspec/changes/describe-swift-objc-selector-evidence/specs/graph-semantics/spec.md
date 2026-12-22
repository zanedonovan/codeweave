## ADDED Requirements
### Requirement: Distinguish Swift selector spelling from interop identity
The system SHALL distinguish an Objective-C selector candidate from an actual cross-language call or compiler-verified ABI.
#### Scenario: Explicitly annotated declaration
- **WHEN** a supported declaration has an exact attached Swift attribute, valid complete parameter labels and an unambiguous owner
- **THEN** the SDK MUST expose its source-backed candidate spelling without asserting runtime use, without leaking arbitrary source literals, and without granting a setter to a read-only declaration.
#### Scenario: Shadow, unsupported metadata or unrelated caller
- **WHEN** a spelling appears only in comments, unrelated attributes, strings, unsupported expressions or under a competing receiver identity
- **THEN** the graph MUST NOT synthesize a call from that spelling, and a negative annotation MUST veto exposure.
#### Scenario: Unknown caller source
- **WHEN** a candidate has a matching global spelling but no receiver, target scope and complete signed selector evidence
- **THEN** the resolver MUST NOT publish a cross-language call. Positive source-level evidence, mock-resolver expectations and helper-level name mappings MUST be counted separately.
