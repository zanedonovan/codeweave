## ADDED Requirements

### Requirement: Prove local lease and file-read boundaries on the native implementation
Native comparison SHALL distinguish kernel lease ownership, an authorized existing-file read, and a SQL projection from original Node-side conventions.

#### Scenario: An owner releases a graph lease
- **WHEN** a process holds the actual local writer lease and another acquisition contends, then the owner exits
- **THEN** the contender cannot publish while the lease is held, can subsequently acquire without unlinking or reading a stored PID, and the marker alone does not grant ownership.

#### Scenario: Existing-file navigation
- **WHEN** explicit checkout navigation resolves a regular admitted input or encounters a link or absent leaf
- **THEN** the intended regular input can be served after revision verification but no link setting grants an outside read; the native existing-file operation does not authorize creating an absent path.

#### Scenario: Archive damage and optional metadata
- **WHEN** a fixture supplies malformed optional text or an authoritative native representation is inconsistent
- **THEN** raw legacy column admission and real native field behavior remain separately observable; a failed authoritative lookup must neither return a partial result nor rewrite the graph.

#### Scenario: Comparing empty assertion loops
- **WHEN** the original test enumerates no matching native records before asserting
- **THEN** the literal execution and assertion guard are distinguished and no successful asserted behavior is credited for that lane.
