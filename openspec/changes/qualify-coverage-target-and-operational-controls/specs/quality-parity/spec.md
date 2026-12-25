## ADDED Requirements

### Requirement: Target-scoped coverage evidence retains absent counters
Coverage measurement SHALL retain the complete tracked source inventory and every required workspace executable artifact. Declaration-only source and target-inactive fallback source may be classified only using exact reviewed bytes and applicable actual target facts. These absent counters MUST NOT be credited as covered lines or branches.

#### Scenario: An inactive platform fallback is not instrumented
- **WHEN** an explicitly targeted supported Unix workspace run omits the unchanged source containing only active argument declarations and inactive non-Unix fallback bodies
- **THEN** retain that path as target-inactive unmeasured source; any changed bytes, conflicting or missing target evidence, or target on which those bodies are active fails closed if counters remain absent.

#### Scenario: A declared artifact is missing
- **WHEN** an expected workspace executable or build-script artifact from the actual build is missing
- **THEN** no smaller object roster may silently substitute for the full measurement.

### Requirement: Existing operational controls contribute actual profile evidence
The coverage run SHALL execute required confined operational controls against the same actual instrumented ordinary CLI and retain their real status and shared profile evidence. A failed, timed-out or unmeasured control MUST NOT qualify coverage; numeric counters remain distinct from that gate.

#### Scenario: A control has no direct profile evidence
- **WHEN** the actual control fails, times out, or emits no qualifying direct runtime profiles
- **THEN** the control remains non-success and any measurable counters are reported without claiming complete coverage.
