# Source-grounded React Native event evidence

Neither an event string nor a method named `emit` proves a listener is called. In [React Native 0.74](https://github.com/facebook/react-native/blob/v0.74.0/packages/react-native/Libraries/EventEmitter/NativeEventEmitter.js#L26-L35), `NativeEventEmitter(module)` takes a module for listener bookkeeping but delivers over a **global** `RCTDeviceEventEmitter`. `possible_event_callback` and `possible_event_subscription` are conservative source relationships. They do not prove installation, delivery, unique runtime routing or who ultimately supplied a wrapper argument.

| Source input | Frozen Rust | Current Rust | What the original did |
| --- | ---: | ---: | --- |
| Three exact upstream Vitest cases, separate projects | 0 event links each | 0 each | One imperative cross-file call per case, despite an unbound JS emitter or unrelated/unknown native source |
| Authored two-platform fixture | 0 | 2 | Connected the same two function pairs as `calls`, with two other cross-file edges listed separately in the JSON |
| Authored stale/missing registration | 0 | 0 | Still inferred both calls |

**Scope.** JS: direct RN value imports, one top-level const emitter built with a concrete NativeModules property, literal identifier-like event, local function callback or one parameter returned directly by a subscription wrapper. Java: compatible explicit RN base class/import, literal module name, named exported method containing the actual getJSModule/device-bus emit chain, and a concrete ReactPackage method returning a known one-element Collections.singletonList factory. Objective-C: a single unconditionally exported, same-file RCTEventEmitter subclass, a literal supportedEvents return, and direct `self` send as the source method’s sole statement. Unsupported constructors, computed strings/listeners, other SDK versions/aliases/factory shapes, dynamic registration, transitive reexports, and general interprocedural event propagation are intentionally not inferred. Relevant module, package or value ambiguity and groups of more than 256 possible pairs cause abstention; not a claim that delivery is impossible. No device/app was run.

The paired probe matches the three original filesets against pinned upstream AST-extracted test data. It runs each project through three local CLIs and captures cross-file edge kinds and both natural node ranges. The authored inputs live separately, not counted as three original strict-parity improvements. Input hashes and hashes of the measured Rust executables are in `observed.json`.

```sh
cargo test --locked --offline -p cg-indexer --test rn_events --test native_mobile
cargo build --locked --offline --bin codeweave
python3 verification/rn_events/probe.py --upstream ../upstream --before /path/to/e75ebbb-cli --after target/debug/codeweave --out /tmp/observed.json
python3 verification/rn_events/mutate.py --root . --target target --output /tmp/mutants.json
```
See the active OpenSpec change `ground-native-event-links` for scenario/test mapping and release gates.
