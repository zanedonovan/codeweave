## ADDED Requirements

### Requirement: Source-bound nested React wrapper rendering

The canonical TS/JS graph MUST recognize a directly declared top-level const component when exactly one imported React memo wraps exactly one independently imported React forwardRef with an inline synchronous directly evidenced renderer.

#### Scenario: An exact nested component is source-bound
- **WHEN** both direct wrapper calls and the direct renderer pass the existing runtime import authority and the new bounded nested profile
- **THEN** the canonical graph MUST publish the component and the renderer's actual body observations under its declaration, and retain the established ordinary JSX consumer navigation.

#### Scenario: A nested render body directly references another component
- **WHEN** an exact returned JSX tag has two proved direct argument ancestors ending at the unique canonical component's matching top-level declarator span and file parent, and the existing target resolution and SCIP guards pass
- **THEN** the graph MUST publish only the corresponding runtime-unverified JSX reference at the original tag site, not an imperative call.

#### Scenario: The nested profile is unproved
- **WHEN** source import authority, direct argument/renderer shape, canonical owner, shadow/ambiguity or compiler-owned endpoint policy cannot qualify
- **THEN** no new inferred nested relationship may be granted, the prior wrapper behavior and compatibility walker remain unchanged, and no raw parity credit is inferred from a corrected fixture.
