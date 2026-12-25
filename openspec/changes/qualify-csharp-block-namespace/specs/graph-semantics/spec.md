## ADDED Requirements
### Requirement: Source-qualified C# same-file block namespace factory chains
The graph MUST navigate the bounded existing nominal factory chain inside one exact explicit block namespace only when source and graph ownership agree.
#### Scenario: Explicit single namespace with compatible local factory and member
- **WHEN** a complete ordinary C# source file contains one simple block namespace with ordinary direct classes, an eligible direct method calls an accessible unique static factory returning a declared same-file class, and the member is unique and accessible
- **THEN** the exact raw call coordinate links to the declared method in the same namespace, with explicit heuristic namespace basis and runtime verification false.
#### Scenario: Authority conflicts and reconciliation
- **WHEN** namespace or member identity is ambiguous, unsupported layout or source spelling, nested or partial type, global using, duplicate namesake, compiler authority, inaccessible method or withdrawn declaration defeats that proof
- **THEN** the named profile MUST abstain and not authorize arbitrary fallback. Ordinary existing global behavior remains separate; warm/fresh and restoration agree.
