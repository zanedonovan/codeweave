## ADDED Requirements

### Requirement: Attribute local parity observations to their actual boundary

The census SHALL require exact original declaration identity, pinned input and independently captured subject hash before marking a new paired body. It MUST NOT credit reference-only results, classify different operations as equivalent, or double-count an overlapping body in the original-site total.

#### Scenario: An original-only renderer or unsupported backend identity is observed

- **WHEN** a CLI or native library does not execute the renderer assertion, or a specific Node driver-name assertion executes against a different driver
- **THEN** the former receives no paired-body credit, while the latter remains a raw failed assertion if reached; independent equivalent behavior is reported separately.

#### Scenario: A plausible but different real test has the same location count

- **WHEN** a report substitutes a case, transport, executable or pinned test bytes while keeping all aggregate counts unchanged
- **THEN** matching fails rather than declaring the substituted result covered.
