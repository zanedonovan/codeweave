## ADDED Requirements
### Requirement: Source-backed imported instance calls
A method binding MUST use an authenticated value import, scoped constructor assignment, and a unique public instance method of the declared class, not merely a matching method name.
#### Scenario: Class gains a method
- **WHEN** an unchanged caller constructs an explicitly imported class and its module gains the named method
- **THEN** the eligible site links to that declaration and retracts when the source evidence is removed.
