## ADDED Requirements
### Requirement: Authenticate statically modeled Java annotation members
The producer SHALL only model a Lombok-generated accessor on verified source evidence for its Lombok annotation; this MUST NOT assert that annotation processing ran.
#### Scenario: Explicit Lombok source identity
- **WHEN** a supported field or class annotation names a known qualified Lombok provider or exactly imports it without local shadowing
- **THEN** expose its modeled members with provenance distinguishable from written methods.
#### Scenario: Same simple name in other code
- **WHEN** an annotation belongs to a different package or is shadowed, unresolved, or opts out of generation
- **THEN** do not materialize an accessor just because its spelling resembles a Lombok annotation.
#### Scenario: Repository invalidates default processor model
- **WHEN** a checkout declares a type in the Lombok provider package tree or an ancestor lombok.config within the admitted checkout makes default accessor naming uncertain
- **THEN** suppress provisional Lombok nodes and their links before publishing, including cached inputs; never read config values or suppress compiler-returned symbols on spelling alone.
### Requirement: Separate declaration evidence from runtime claims
A native replay SHALL report each unchanged assertion result at the actual extraction or publication operation.
#### Scenario: Unproven runtime or source binding
- **WHEN** a React helper is unbound or an ArkTS feature lacks source, SDK or registry evidence
- **THEN** preserve that distinction rather than adding a made-up runtime call.
### Requirement: ArkUI declared attribute ownership
The analyzer SHALL emit a local source navigation candidate only for an unambiguous directly declared extension on the exact component receiver and argument count, never for a component attribute solely by spelling.
#### Scenario: Explicit typed extension
- **WHEN** a component attribute site in a struct's build method has the same receiver, spelling and arity as a unique local @Extend declaration
- **THEN** link to that declaration at the observed source position without asserting runtime rendering.
#### Scenario: Ambiguity
- **WHEN** the receiver differs, the provider is shadowed, multiple declarations compete, scope is compiler-owned, or an ordinary property elsewhere shares the name
- **THEN** no link is added by this rule.
