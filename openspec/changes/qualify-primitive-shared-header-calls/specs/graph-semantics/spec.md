## ADDED Requirements

### Requirement: Explicit shared-header primitive call navigation
The analyzer SHALL add a static C-family primitive call only when the exact supported declaration and unique same-dialect definition share a header admitted for both ordinary translation units, and a direct supported call has exact literal arguments, expected result and source ownership. It MUST NOT infer a callee from an unproved bare name.

#### Scenario: An ordinary supported shared declaration is visible
- **WHEN** a single supported same-dialect definition and an ordinary niladic caller include the same admitted header, with an exact primitive signature and direct compatible call
- **THEN** the graph records the source-bound call at its original coordinates with a distinct heuristic basis and runtimeVerified false.

#### Scenario: Signature or authority is unproved
- **WHEN** the declaration, return type, arguments, dialect, unique identity, default header admission or caller scope is not proved, or compiler ownership covers a participant
- **THEN** this rule adds no call; neither compiler validity nor runtime dispatch is inferred.

#### Scenario: The proof changes in a warm index
- **WHEN** the declared header, competing definition or include configuration changes
- **THEN** the warm graph withdraws or restores the call as the exact proof changes and agrees with a fresh index.
