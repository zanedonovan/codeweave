## ADDED Requirements

### Requirement: Bounded positional inferred callback array extent

The graph MUST support the existing qualified C/C++ direct callback pointer array and static positional registration table profile when an exact nonempty ordinary initializer determines an omitted array extent from one to 32 entries.

#### Scenario: Inferred extent with exact ordinary initializer
- **WHEN** an otherwise supported declaration contains exact empty brackets and a bounded positional initializer with valid unique callback values
- **THEN** the graph MUST publish the existing source-value relation only, retaining the natural raw reference identity and runtime verification false.

#### Scenario: Unsupported extent or positional shape
- **WHEN** an extent is an unsupported expression, a list is empty or over the bound, or initialization includes a designated, duplicate or unproved value
- **THEN** the graph MUST abstain rather than infer pointer flow, and warm, fresh, restoration and disabled-value results MUST preserve existing authority.
