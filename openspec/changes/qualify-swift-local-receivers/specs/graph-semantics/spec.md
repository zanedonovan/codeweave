## ADDED Requirements

### Requirement: Source-qualified immutable Swift local receiver navigation
The graph MUST retain unresolved source facts and MUST only add the supported source-linked possible method relation from a directly proven immutable local construction. It MUST NOT assert observed dynamic execution.

#### Scenario: Proven ordinary local receiver
- **WHEN** an ordinary root Swift function declares a fresh immutable local from one unambiguous supported niladic class constructor and returns a direct compatible niladic instance member call
- **THEN** the graph MUST navigate the exact source member using its actual caller, declaration and UTF-16 source call coordinates, with possible-virtual semantics and runtimeVerified false, and MUST NOT attach to a same-named unrelated member.

#### Scenario: Incompatible or untrusted receiver evidence
- **WHEN** the binding is mutable or rewritten, candidate member or constructor is inaccessible, ambiguous or unsupported, declarations/aliases/extensions compete, source scope cannot be certified, raw positions/ownership disagree or the containing file is compiler-owned
- **THEN** this source profile MUST abstain rather than choose by member spelling.

#### Scenario: Incremental source evidence
- **WHEN** a published eligible receiver changes or its authority is invalidated and then restored
- **THEN** the resulting relation MUST retract or retarget as supported, match an independent fresh index, and restore only the newly proven relation; an unchanged sync MUST be a no-op.

### Requirement: Fixed cohort and boundary verification
Verification MUST distinguish exact pinned original assertion bodies from authored compiler/navigation or existing native guard controls, with no new original credit for the latter.

#### Scenario: Authenticated compiler and unchanged source
- **WHEN** the missing exact Swift receiver passes under the authentic compiler and the unchanged original and native bodies are replayed
- **THEN** the measured result MUST use the same fixed 32 invocations, keep actual remaining unsupported/invalid cases explicit and record authored negative controls separately.

#### Scenario: Existing R6 authority boundaries
- **WHEN** literal-bodied source, argument/census boundaries, or conflicting raw caller/target ownership are tested
- **THEN** tests MUST assert the existing supported source behavior and conservative abstention without changing the product mechanism or upstream denominator.
