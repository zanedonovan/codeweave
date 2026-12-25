## ADDED Requirements
### Requirement: Verify exact ownership when cleaning bounded local Git children
On macOS and Linux a group signal SHALL require an exact still-owned unreaped direct child and a verified original process group. A missing group lookup SHALL NOT imply success without a proven exact child exit, exact reap, and group absence. Cleanup SHALL remain bounded and fail closed when ownership or group identity is uncertain.

#### Scenario: An exited child is no longer visible to getpgid
- **WHEN** the child has exited but has not yet been reaped and the operating system reports no process-group lookup for its PID
- **THEN** cleanup observes that exact child exit without guessing a group signal, reaps that exact child, and permits subsequent Git operations only if the original group is absent.

#### Scenario: The exact child ignores graceful termination
- **WHEN** the bounded graceful interval ends while the original direct child is still owned and its process group remains proven
- **THEN** cleanup may send the force signal to the verified group within the shared cleanup budget and must reap the child before admitting subsequent operations.

#### Scenario: Lost wait ownership or unavailable group proof
- **WHEN** exact child ownership cannot be established, the group differs, a signal is not permitted, or the group remains present after reaping
- **THEN** cleanup fails closed, refuses guessed group signals or signals to a reaped leader, and refuses subsequent Git launches in that process.

#### Scenario: Portable fixture admission
- **WHEN** tests create a valid checkout beneath an operating-system temporary-directory alias or observe EOF on a disconnected UNIX stream
- **THEN** tests exercise the real canonical checkout and accepted EOF outcome while retaining all explicit replacement, symlink, hard-link, timeout and unsupported-socket refusal assertions.
