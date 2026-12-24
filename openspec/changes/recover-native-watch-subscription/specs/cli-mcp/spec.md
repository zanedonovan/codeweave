## ADDED Requirements

### Requirement: Native watcher subscription recovery is independent of graph publication
Reported native notification failure SHALL invalidate observation coverage for the current subscription and preserve a bounded full-reconciliation intent. A successful graph publication alone SHALL NOT certify a failed or superseded subscription.

#### Scenario: An existing backend reports an error
- **WHEN** the current owned native subscription reports a backend error
- **THEN** the supervisor SHALL retain a full-reconcile generation, mark subscription coverage uncertain, retire only that backend and schedule bounded re-registration of the same held checkout. Repeated or superseded callback errors SHALL NOT multiply allocations, postpone repair or authorize reading another root.

#### Scenario: The backend indicates missed notifications without a reported backend failure
- **WHEN** a current backend emits a rescan indication
- **THEN** the queue SHALL request full reconciliation without inventing a backend failure or dispensing with periodic checks.

#### Scenario: Replacement subscription is not yet reconciled
- **WHEN** re-registration fails or a new backend is registered while an older scan may still be in-flight
- **THEN** successful full scans while unregistered, or publications captured before the current registration, SHALL NOT mark notification coverage recovered. Uncertain coverage continues bounded full reconciliation. Only the matching new registration plus fenced successful full scan can mark that observation recovered.

#### Scenario: Owner shuts down or checkout identity is lost
- **WHEN** an owner stop, signal or failed held checkout/visible identity verification during registration/recovery is observed
- **THEN** the supervisor SHALL cease its own watcher recovery without retargeting another path or owner; existing atomic publication, writer lease and runtime drain guarantees remain unchanged.

#### Scenario: A graph client reads from a watched archive
- **WHEN** the existing watched-repository observation receipt is supplied with an authorized graph read
- **THEN** any additive subscription state SHALL distinguish uncertain coverage from publication backoff and SHALL NOT expose file names, raw error paths, unrelated repositories or a claim of source freshness.
