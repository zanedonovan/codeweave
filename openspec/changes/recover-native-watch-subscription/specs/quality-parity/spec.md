## ADDED Requirements

### Requirement: Evidence distinguishes watcher resource failure from graph failure
Verification SHALL preserve unchanged original resource-fault bodies and observed differences in callback and disabling policy, separately from native lifecycle behavior.

#### Scenario: Node watcher resource tests exercise injected APIs
- **WHEN** the four selected pinned watcher bodies (#135, #167, #211, #219) execute against the unchanged original
- **THEN** their observed original assertions MAY be reported as reference-only. They SHALL NOT be counted as authentic native OS resource failures or new paired raw sites. Earlier #278/#338 outcomes stay attributed to their existing paired scope.

#### Scenario: Native recovery is qualified
- **WHEN** the actual native resource/rearm checks run
- **THEN** they MUST distinguish actual isolated OS descriptor exhaustion, injected typed backend errors, actual kernel events, fenced publication and prior/current graph data. A refused setup, compile failure, or shared quota manipulation SHALL NOT be credited as a passing recovery control.
