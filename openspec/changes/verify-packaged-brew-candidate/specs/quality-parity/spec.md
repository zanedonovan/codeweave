## ADDED Requirements

### Requirement: Independent packaged candidate Brew qualification
The opt-in QA route SHALL use all four target archives from one successful exact current candidate attempt, with exact source and run/attempt identity, sidecars, complete SHA256SUMS, actual archive members and canonical stable formula. It SHALL run real native-host standard Homebrew installation of the private localized formula, preserving every checksum and formula byte except its four exact stable artifact URL values.

#### Scenario: Exact prebuilt package is installed through a local temporary tap
- **WHEN** a checked candidate attempt and matching native host are available
- **THEN** install via actual stable-spec Brew, run its formula and HTTP/stdio tests, and verify exact archived executable architecture/bytes, compatibility alias and installed asset/notice inventory and bytes.

#### Scenario: Candidate custody or actual installation fails
- **WHEN** a target, run, archive, checksum, URL rewrite, install or installed byte evidence is missing, changed, nonnative or unavailable
- **THEN** refuse qualification, preserve actual diagnostics and never convert the failure to a passing release or HEAD result.

### Requirement: Preserve existing release and HEAD authority
The optional packaged-candidate route SHALL NOT publish a release or formula, skip dependencies, manually populate a keg, or substitute this result for HEAD, post-publication stable or existing mandatory gates.

#### Scenario: Other release routes
- **WHEN** an existing tag/manual/HEAD/reference/coverage route or ordinary binaries route runs
- **THEN** preserve existing native/HEAD/strict/stable gates and publication behavior; this optional consumer is not enabled.
