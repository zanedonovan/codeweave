## ADDED Requirements

### Requirement: Exact Dart sibling-import conformance navigation
The graph MUST admit a supported declared static factory-result call through a single exact ordinary relative Dart sibling import to the uniquely selected public instance method on the declared superclass. It MUST NOT infer an arbitrary target from an unbound name or claim runtime dispatch.

#### Scenario: Explicitly imported public superclass owns the member
- **WHEN** a certified local static factory result extends an ordinary public class in its one exact admitted sibling import, with the call in an admitted niladic top-level function block
- **THEN** the graph navigates to the unique supported niladic member of that declared type with runtime-unverified provenance

#### Scenario: Local precedence or unknown import authority
- **WHEN** a nearer local member decides the selector, a competing or unsupported declaration exists, a private/foreign import or source binding is requested, or either endpoint has compiler authority
- **THEN** retain the supported nearer member or withhold the imported candidate, with stale edges removed on a subsequent sync
