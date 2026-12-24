## ADDED Requirements

### Requirement: Explicit Kotlin legacy native source export evidence

Codeweave MUST qualify Kotlin legacy exports only from a unique authentic
SDK-declared final module and equally scoped explicit Java factory. The actual
imported NativeModules source call and compiler authority MUST govern
publication. This is possible source navigation, not observed runtime
activation or delivery.

#### Scenario: An explicit valid module, factory and source caller

- **WHEN** a scoped React Native 0.74.0 project contains a uniquely qualified
  Kotlin module with exact literal name and ordinary ReactMethod declaration,
  a matching unique explicit Java factory and actual imported JS source call
- **THEN** the source relationship is available at exact graph declaration and call coordinates

#### Scenario: Missing, incompatible or ambiguous authority

- **WHEN** a module, method, SDK import, factory, package scope or literal
  caller is missing, unsupported, competing or compiler-covered
- **THEN** the Kotlin source relationship is not synthesized; previous
  Java, Objective-C and Expo handling remains unchanged

#### Scenario: Rebinding and publication

- **WHEN** the declared provider, module, method, source caller, manifest,
  or compiler input changes or is removed
- **THEN** warm and fresh publication agree and removed evidence retracts;
  an unchanged reindex does not publish again
