## ADDED Requirements

### Requirement: Bounded read-only and implicit-tag callback registration tables

The graph MUST extend its supported explicit static C/C++ positional callback table profile to one exact const qualifier and the directly declared C++ local struct tag spelling where source authority proves it unambiguous.

#### Scenario: Explicit read-only and exact local C++ implicit tag
- **WHEN** a supported positional table uses one exact const qualifier or the exact immediately preceding complete C++ tag and retains the existing shared header and raw callable value proof
- **THEN** the graph MUST publish only the existing exact source-value reference relation, preserving raw identity and runtime verification false.

#### Scenario: Type hiding or unsupported table declaration
- **WHEN** a qualified or aliased type, volatile or multiple qualifiers, intervening declaration, same-name function hiding the implicit tag, unsupported aggregate, or competing provider makes authority uncertain
- **THEN** the graph MUST abstain rather than infer a layout or dispatch, and warm/fresh/restoration must agree.
