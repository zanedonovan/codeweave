## ADDED Requirements

### Requirement: Explicit bounded queued read admission
Read-only CLI MCP transports SHALL retain the existing fail-fast default and MAY enable a bounded, operator-selected read queue. Each configured stage SHALL admit at most the existing eight active operations and eight pending waiters, with a one-second pending wait limit. No waiter SHALL consume an active worker or read an HTTP body before gaining admission.

#### Scenario: Authorized request burst
- **WHEN** an explicitly queued server has all active slots occupied
- **THEN** up to eight pending requests may wait for a single permit in the semaphore's queue order; excess or expired requests receive the existing retryable busy/error response.

#### Scenario: Pending cancellation and active retention
- **WHEN** a queued request is cancelled or dropped, or an active caller cancels
- **THEN** the queued request never begins work and releases waiting capacity; an already-running blocking read retains its active permit until it really exits.

### Requirement: Queued admission retains request authority and bounds
Scope, bearer and Origin validation, tool grants, provenance, source policy and existing byte/concurrency limits SHALL remain unchanged.

#### Scenario: HTTP authority before admission
- **WHEN** an HTTP request fails bearer or Origin policy
- **THEN** it cannot consume a queued/active read permit or body allocation; admitted authorized bodies retain the current deadlines and byte caps.

#### Scenario: Bridge and default compatibility
- **WHEN** the operator uses the bridge with or without the explicit queue
- **THEN** only admitted requests reach the existing authenticated SDK client, with no automatic retry or scope change; without opt-in all existing fail-fast surfaces remain unchanged.
