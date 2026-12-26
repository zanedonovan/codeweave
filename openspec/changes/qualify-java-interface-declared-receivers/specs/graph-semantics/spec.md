## ADDED Requirements

### Requirement: Explicitly imported Java interface declaration receivers

The local graph SHALL retain the existing bounded Java receiver proof and MAY link a supported call to one exact public top-level interface's direct bodyless instance method declaration when source and graph ownership agree. It MUST NOT identify a concrete runtime implementation or change raw observation coordinates.

#### Scenario: Explicit imported interface with exact declaration
- **WHEN** an ordinary explicitly typed parameter or constructor-assigned final field directly invokes an unambiguous supported bodyless member of its uniquely imported public interface
- **THEN** the graph SHALL expose the declaration-level possible-virtual link at the natural raw site with runtime verification false, without linking an unrelated same-name member or implementation.

#### Scenario: Unsupported or ambiguous interface authority
- **WHEN** the interface/member is inaccessible, overloaded, inherited, generic, body-bearing, static, private, noncanonical, compiler-owned or outside the bounded source profile
- **THEN** withhold the interface link rather than selecting an implementation, changing the raw graph or broadening receiver inference. Valid unaffected declarations retain their exact links, with warm and fresh publication agreement.
