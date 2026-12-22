# A registration spelling is not a registered method

A source navigator can now take a developer to two previously invisible names without declaring a callable method. The literal Kotlin project imports `Module` only. In [Expo SDK 49](https://github.com/expo/expo/blob/sdk-49/packages/expo-modules-core/android/src/main/java/expo/modules/kotlin/modules/Module.kt#L32-L38), `ModuleDefinition` is a top-level extension on that class. The Objective-C project writes `RCT_EXPORT_METHOD` but has no corresponding source import. [React Native v0.74](https://github.com/facebook/react-native/blob/v0.74.0/packages/react-native/React/Base/RCTBridgeModule.h#L191-L193) defines the macro; this file does not establish that the referenced definition is in effect. An indirect build setting could change either result. No build environment or runtime registration was observed.

| Pinned original source | User-visible typed search hit | Strict original cross-file calls still not reproduced |
| --- | --- | ---: |
| `expo-platforms`: `android/BatteryModule.kt` | `getBatteryLevelAsync`, line 5, columns 26–46 | 2 reciprocal platform-method calls |
| `rn-legacy`: `RNThing.m` | `uniquePingMethod`, line 3, columns 18–34 | 2 reciprocal platform-method calls, 1 JS-to-ObjC call |

Positions are 1-based lines and half-open, zero-based UTF-16 columns. In both raw inputs the hit is **native_registration_site**, `registrationVerified: false`, `isExported: false`, `callable: false`. There is exactly one lexical `contains` edge; no calls, platform alternatives or generic references to it. Adding the missing source import/header on a proper positive control replaces its syntax site with the normal method; qualifying both platforms can establish alternatives, not an imperative platform-to-platform call. A candidate is deliberately not an exact match for upstream's method endpoint.

The Kotlin fallback supports one unambiguous canonical Module import and a direct, generic AsyncFunction with a real string literal and a registered-looking module body. Object, property, parameter, function and typealias shadow evidence, char literals, wildcard/competing imports, dynamic/nested calls, package mismatch and excessive groups cause abstention. For ObjC the real raw parser must locate the precise macro identifier and first selector token inside the matching implementation. The fallback handles no-arg and one simple typed-arg forms, not general preprocessing. Tentative counts are capped at 256 per-owner group (also 256 directives per ObjC source), and source-free retention and exact SCIP ownership are respected.

`observed.json` contains pinned source hashes, CLI executable digests and complete cross-file endpoint sets for each raw/positive/negative project. The typed hit is read through the native CLI query and the explicit local compatibility `--path` query; metadata and incident edges are read from its published SQLite snapshot. `event-regression.json` records the separately repeated three original unbound event cases and the existing two authored controls. Neither measurement is production-wide precision or token savings.

```sh
cargo test --locked --offline -p cg-indexer --test native_registration_sites --test native_mobile --test rn_events
cargo build --locked --offline --bin codeweave
python3 verification/native_sites/probe.py --upstream ../upstream --before /path/to/1d543ae-cli --after target/debug/codeweave --out /tmp/native-sites.json
python3 verification/rn_events/probe.py --upstream ../upstream --before /path/to/1d543ae-cli --after target/debug/codeweave --out /tmp/event-controls.json
python3 verification/native_sites/mutate.py --root . --target target --output /tmp/native-site-mutants.json
```

Source review passed for `c421e1f`. OpenSpec `record-native-registration-sites` stays active pending release acceptance.
