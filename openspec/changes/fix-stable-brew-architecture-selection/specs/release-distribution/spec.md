## ADDED Requirements

### Requirement: Stable native Brew architecture requirements

The generated stable formula MUST declare the matching scalar 64-bit architecture requirement within each supported operating-system and architecture archive branch. It MUST NOT express alternative architectures as a single array requirement, widen supported architectures, or substitute source builds for verified packages.

#### Scenario: Four verified native archives generate the stable formula

- **WHEN** the verified four-target archive set is rendered as the stable Homebrew formula
- **THEN** each of the four exact platform branches contains its own scalar ARM64 or x86_64 requirement and the matching verified archive URL and checksum, with all existing package custody and release gates unchanged.
