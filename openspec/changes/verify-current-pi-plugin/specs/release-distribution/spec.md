## ADDED Requirements

### Requirement: Optional current Pi package qualification

An optional local Linux QA mode SHALL verify the current manifest-matching inert plugin against an explicitly supplied trusted Pi package, Node and native executable with expected entry/manifest/executable hashes. The verifier SHALL run actual registration and discovery in private synthetic state, deny external socket use, and independently exercise the matching stdio launch. It MUST NOT invoke vendor model sessions, log in, download dependencies or modify the operator's client profile.

#### Scenario: Current package registers and unregisters

- **WHEN** the current assets and expected runtime hashes match
- **THEN** the actual Pi package lifecycle lists and discovers the exact read-only Codeweave descriptor, removes its registration while preserving staged source, and the independent actual stdio probe invokes a private literal launcher alias proven to resolve to the pinned executable, discovers Explore and reads its controlled indexed fixture.

#### Scenario: Identity or registration mismatch

- **WHEN** a listed asset, expected runtime identity, fixed Pi entry or discovered registration state differs
- **THEN** the verification fails rather than staging/executing substituted client code or reporting success.

The result SHALL distinguish isolated fresh-loader discovery from model-session tool invocation; the operator-supplied transitive dependency tree and source-build provenance remain separate evidence.
