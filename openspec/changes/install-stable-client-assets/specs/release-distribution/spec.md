## ADDED Requirements

### Requirement: Verified matching stable client asset installation

A generated stable formula SHALL be derived only after the existing complete candidate archive and checksum verification and SHALL install the verified release's exact inert client/service asset names with the binary and existing notices. HEAD SHALL continue to build from its current source and install its matching manifest assets. No client registration, service startup or release authorization SHALL be implied.

#### Scenario: Stable installed matching assets
- **WHEN** a previously qualified published release is installed through the existing stable Homebrew matrix
- **THEN** the installed client asset tree and fixed license/grammar bytes match the source, the Cargo notice tree matches its declared bounded inventory, and the actual installed plugin is exercised against the installed binary before promotion.

#### Scenario: Invalid archive or installed assets
- **WHEN** the archive verification fails, the stable staged manifest differs from the verified name list, a listed source or installed asset is unsafe, a fixed source byte differs, or the installed tree has missing or extra declared notices or assets
- **THEN** generation, installation or verification fails and the existing promotion gate cannot complete.

#### Scenario: HEAD and prior tagged source compatibility
- **WHEN** HEAD is installed or an earlier pinned tagged release is evaluated using its own matching source
- **THEN** the existing respective source-build or pinned verification behavior is preserved, without interpreting a mismatched archive format as successful new-format qualification.
