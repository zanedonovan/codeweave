## ADDED Requirements
### Requirement: Qualify explicit Java interface declaration-to-implementation navigation
When supported source declarations establish an ordinary explicit interface contract, the graph SHALL report only source-certified qualified implementation candidates; a Spring stereotype SHALL NOT establish an execution or runtime bean relation.

#### Scenario: Explicit contract with recognized stereotype
- **WHEN** a unique ordinary public implementing class explicitly implements a uniquely identified supported public interface in the same authenticated source scope, each required source declaration has a unique compatible public concrete implementation, and an implementation annotation has exact recognized Spring stereotype source identity without competing/shadowed authority
- **THEN** the graph SHALL expose the existing declaration-to-implementation navigation edge with its possible-virtual qualifier and runtimeVerified=false; actual field call observations and opposite-direction overrides SHALL remain distinct; it SHALL NOT attach direct_call_site or positive static-flow evidence, relabel this AST-only relation as derivedFrom=scip, or present proof of runtime Spring injection, selected bean or direct invocation.

#### Scenario: Ordinary exact fixed-arity overload matching
- **WHEN** supported method declarations have exact ordered primitive or uniquely source-resolved accessible ordinary nominal parameter identities, compatible exact return identity, unique source node/range and no unmodeled competing declarations or incomplete contract
- **THEN** the graph SHALL associate the matching declared interface member and implementing member using their source-qualified signature and exact site, rather than their unqualified name or arity alone; distinct supported overloads MAY be emitted only with unambiguous complete signature and source ownership evidence.

#### Scenario: Ambiguous or unverified declaration, annotation or compiler authority
- **WHEN** counterfeit, shadowed or unknown annotations, unsupported or duplicate/ambiguous overloads, incomplete signature/return/accessibility or scope proof, missing or incompatible required members, source owner collisions, implicit type/registration guesses, or compiler-covered required evidence prevents unique source proof
- **THEN** heuristic publication SHALL abstain while preserving raw declarations and compiler-authoritative facts. It SHALL NOT manufacture an interface implementation or use another runtime mechanism as a substitute.

#### Scenario: Lifecycle of a certified implementation
- **WHEN** a previously admitted implementation, method signature, annotation authority, scope boundary or compiler coverage is changed, removed, made ambiguous and restored
- **THEN** full warm synchronization SHALL retract/restore the corresponding qualified declaration edges as an independent fresh index, and unchanged input SHALL be a no-op; source-free persisted graph and original raw extraction identities SHALL be preserved.


#### Scenario: Explicit compiler coverage transition on unchanged source
- **WHEN** an independently qualified source-only declaration candidate lies within a newly accepted real compiler-owned document and that authority is later explicitly removed according to the existing policy
- **THEN** the AST-only candidate SHALL be withheld during coverage, without duplicating compiler-derived navigation, remain distinct from any separately qualified compiler relation, and recertify after authorized removal only when the current complete independent source evidence permits; warm/fresh snapshots agree and an earlier pinned reader remains unchanged.
