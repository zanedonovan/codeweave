## ADDED Requirements

### Requirement: Bounded abandoned stdio startup
On supported POSIX hosts, standalone stdio serving and its shared client bridge SHALL bound the wait for initial input on an inherited FIFO or proven connected AF_UNIX stream socket. Readiness SHALL NOT consume bytes, validate a handshake, change descriptor flags, activate source/DB writers or supervise unrelated processes. An explicitly valid bounded duration MAY disable the guard with zero. Other streams, negotiated sessions, foreground HTTP and writer lifecycle SHALL keep existing behavior.

#### Scenario: Abandoned launch
- **WHEN** an eligible inherited descriptor stays open without initial input until the configured deadline
- **THEN** the standalone process exits cleanly without creating an index or starting a remote connection.

#### Scenario: Data or closure before deadline
- **WHEN** an eligible inherited descriptor becomes ready or receives EOF
- **THEN** existing SDK processing receives all original bytes and EOF/error semantics remain unchanged; one byte is not handshake completion.

#### Scenario: Explicit timeout policy
- **WHEN** the operator provides zero, a valid bounded decimal duration, malformed or over-limit configuration
- **THEN** zero disables, valid values bound the no-input wait and invalid settings fail without modifying user state.

### Requirement: Connected local stream eligibility
Socket eligibility SHALL require a proven AF_UNIX SOCK_STREAM connected peer. Classification SHALL inspect only type and family, without performing network operations or collecting address values.

#### Scenario: Node subprocess stdio and other sockets
- **WHEN** stdin is a connected local stream socket supplied by a launcher such as Node, or a listening, datagram, INET or unclassifiable socket
- **THEN** the connected local stream receives the same non-consuming bounded wait as a FIFO; other sockets keep existing SDK behavior.

### Requirement: Deferred authenticated bridge startup
Bridge validation of the configured URL and token SHALL precede readiness, while no remote request SHALL begin until readiness admits the launch.

#### Scenario: Authorized bridge startup
- **WHEN** the valid configured bridge receives its first local bytes
- **THEN** the official authenticated client proceeds normally, retaining the remote scope and default grants, and an abandoned no-input bridge sends no HTTP request.
