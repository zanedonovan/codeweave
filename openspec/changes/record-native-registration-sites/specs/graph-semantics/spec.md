## ADDED Requirements

### Requirement: Preserve a native registration spelling without granting it callable identity
The indexer SHALL distinguish directly observed native registration syntax from a source-supported registered method. A bounded unverified native-registration site MUST expose its source identity and precise range and MUST NOT provide a callable/exported endpoint, manufacture cross-platform calls, or change a strict parity comparison into a pass.

#### Scenario: Literal Expo or Objective-C spelling without known SDK binding
- **WHEN** a scoped Expo source contains the direct generic AsyncFunction registration call with a literal name but lacks evidence binding ModuleDefinition, or a scoped React Native Objective-C implementation has a literal RCT_EXPORT_METHOD declaration but lacks its known SDK header
- **THEN** a `native_registration_site` SHALL report the written proposed name and registrationVerified false, and MUST NOT imply the registration ran, that it names a method at runtime, or a JS or cross-platform call.

#### Scenario: Sufficient SDK binding
- **WHEN** a positive control adds the requisite source import/header and preserves the same valid registration shape
- **THEN** the existing confirmed declaration behavior SHALL be preserved and the unverified candidate MUST NOT be duplicated for that site.

#### Scenario: Unsupported syntax or scope
- **WHEN** only a comment, string, dynamic/computed name, arbitrary nested call, wrong package, or ambiguous evidentiary context is present
- **THEN** the resolver SHALL abstain; source-free storage and compiler-covered files MUST retain their existing restrictions.
