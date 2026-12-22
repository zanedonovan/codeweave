## ADDED Requirements

### Requirement: Source-grounded possible React Native event links
The indexer SHALL publish a React Native event relationship only with a literal event at both a native send and a JS/TS registration, static RN SDK/module identity evidence, and a common admitted RN package. It MUST NOT represent this relationship as a direct call, automatic delivery or private module channel. Repeated indexing MUST preserve the evidence under no-source storage.

#### Scenario: Explicit module and callback
- **WHEN** a corrected fixture registers a Java Battery native module in a declared ReactPackage, emits the literal battery event using the imported RN device event API, and registers a declared local callback with an imported NativeEventEmitter bound to NativeModules.Battery in the same RN package
- **THEN** the graph SHALL expose a `possible_event_callback` from the send-site method to the callback, label the global bus, and SHALL NOT claim runtime delivery.

#### Scenario: Objective-C registered source and wrapper
- **WHEN** an exported RCTEventEmitter subclass declares and sends a literal event via self, and a known JS function forwards its parameter to a verified `emitter.addListener` registration for that event
- **THEN** the graph SHALL expose at most a `possible_event_subscription` to the wrapper, not a call to an unknown future listener.

#### Scenario: Incomplete inputs
- **WHEN** the three unchanged pinned `event-java`, `event-objc` and `event-wrapper` sources lack imports, a bound emitter, registered sender or recoverable callback identity, or when otherwise similar evidence crosses package boundaries or is ambiguous
- **THEN** the resolver MUST abstain rather than join by event spelling. Absence of an edge MUST NOT be described as proof that a global-bus delivery cannot occur.
