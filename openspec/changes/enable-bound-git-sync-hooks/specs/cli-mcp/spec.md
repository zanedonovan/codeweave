## ADDED Requirements

### Requirement: Explicit checkout-bound Git synchronization hooks
The local CLI SHALL offer read-only status and dry-run planning for a fixed subset of ordinary Git event hooks. Installation and removal MUST require explicit apply. No agent RPC or unrelated lifecycle command may install hooks. Automatic refresh SHALL use the exact previously authorized local checkout, archive and published repository, and the explicitly agreed indexing profile, without creating an archive or granting live source authority.

#### Scenario: An ordinary Git repository is explicitly configured
- **WHEN** an owner explicitly applies the approved hook plan for a direct supported local root already bound to the indexed repository
- **THEN** only the selected hook files may change, and an actual subsequent supported Git event can refresh that repository through existing atomic publication.

#### Scenario: A user-owned hook exists
- **WHEN** an explicitly selected supported executable shell hook has no existing managed prefix
- **THEN** installation SHALL preserve all prior bytes and permission bits outside its exact managed prefix, and removal SHALL restore those original bytes without deleting a preexisting hook. Duplicate, unknown, altered, linked or unsafe managed files SHALL be refused.

#### Scenario: A bound archive or checkout changes authority
- **WHEN** archive or checkout identity, validated Git topology, namespace binding or writer ownership no longer matches the recorded local refresh authority
- **THEN** the refresh SHALL refuse instead of opening a replacement for writing, implicitly initializing a repository or broadening source access.

#### Scenario: A failed refresh or absent observation
- **WHEN** extraction or graph/evidence publication fails, the writer is busy, the executable is unavailable or no Git event is observed
- **THEN** no freshness label SHALL be asserted and publication SHALL retain the existing failure-atomic graph contract. Existing user hook execution remains independent of managed refresh failure.
