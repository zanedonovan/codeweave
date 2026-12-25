## ADDED Requirements

### Requirement: Matching native candidate asset inventory

Every newly packaged native candidate SHALL contain the exact same-source inert client and service assets enumerated for HEAD installation. Existing architecture, license notice, target name and checksum requirements SHALL remain intact. The Cargo notice inventory verifies internal consistency, not independent dependency completeness.

#### Scenario: Verified native archive
- **WHEN** a candidate archive is packed and verified
- **THEN** its named client/service bytes match the source manifest, the original license/notice inventory and native executable checks are preserved, and all four architectures carry identical fixed-source assets.

### Requirement: Bounded candidate archive verification

Archive verification MUST stream and bound physical USTAR headers before parsing logical members, refusing extended or nonregular records before reading their bodies. It SHALL require two zero terminators and bounded zero-only trailing padding and check logical inventory, metadata and source bytes without extracting arbitrary paths.

#### Scenario: Unsafe or mismatched archive
- **WHEN** a member is absent, extra, changed, duplicated, case-fold colliding, linked, nonregular, noncanonical or exceeds bounds, or checksums or architecture differ
- **THEN** verification or staging fails, including when a checksum is recomputed for the changed archive.

#### Scenario: Native smoke and separate stable acceptance
- **WHEN** the current native matrix tests a packed candidate
- **THEN** it stages only verified regular members and runs the actual unpacked binary/plugin smoke. New archive packaging MUST NOT qualify stable Homebrew until its matching asset installation has been separately implemented and verified.
