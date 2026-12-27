## ADDED Requirements

### Requirement: Adaptive flow and member display
The shared adaptive Explore Markdown renderer MUST show the original flow heading with an explicit static indexed call-site caveat. A selected canonical member and its matching signature beginning with a literal opening parenthesis MUST display in one escaped code span. Other signature forms, missing signatures, existing source grants and response bounds MUST remain unchanged.

#### Scenario: An indexed method has a parenthesized signature
- **WHEN** an existing adaptive projection selects a member with a canonical name and parenthesized signature
- **THEN** render the joined name and signature in one escaped inline code span, without disclosing any elided source, extra members or unverified runtime claims.
