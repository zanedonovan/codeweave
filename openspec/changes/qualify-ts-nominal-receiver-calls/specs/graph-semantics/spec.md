## ADDED Requirements

### Requirement: Source-bound TypeScript receiver navigation
For the supported ordinary TypeScript receiver forms, the indexer SHALL publish only the nearest uniquely certified compatible instance method declaration as possible virtual navigation. It MUST NOT certify direct execution or substitute an unbound same-name symbol. Compiler-owned evidence and raw reference identities SHALL remain authoritative.

#### Scenario: Explicitly constructed local receiver
- **WHEN** an immutable local is initialized by the supported niladic construction of an unambiguously imported declared class and directly invokes its ordinary niladic member
- **THEN** the published edge identifies the exact call site and actual compatible declaration, qualified as possible virtual dispatch without runtime verification.

#### Scenario: Direct inherited receiver statement
- **WHEN** an admitted class instance method contains the supported direct `this.member()` statement and each declaration and direct base link is certified
- **THEN** navigation reaches the nearest compatible unique declared member, not an unrelated same-named free function or method.

#### Scenario: Unsupported or ambiguous ownership
- **WHEN** a competing module, declaration, member, binding, constructor, unsupported receiver syntax, missing ancestor, compiler-owned intermediate, or uncertain scope prevents certification
- **THEN** the resolver abstains from the heuristic target, vetoes generic fallback at the exact newly managed occurrence even when no edge can be emitted, and preserves independently proven relationships and raw occurrences.

#### Scenario: Revision-bound source evidence
- **WHEN** receiver, ancestry, scope, module admission or compiler authority changes
- **THEN** successful full reconciliation revokes or replaces the old qualified relationship atomically, matches a fresh index, and preserves held older readers; unsupported selective replay or repair must not reuse the certificate or a considered abstention, while unrelated existing ordinary authority remains unchanged.
