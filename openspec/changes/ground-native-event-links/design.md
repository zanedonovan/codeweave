## Context
[React Native 0.74 NativeEventEmitter.js](https://github.com/facebook/react-native/blob/v0.74.0/packages/react-native/Libraries/EventEmitter/NativeEventEmitter.js#L26-L35) uses a global RCTDeviceEventEmitter. A constructor module participates in listener accounting; it is **not** a private event namespace. [RCTEventEmitter.m](https://github.com/facebook/react-native/blob/v0.74.0/packages/react-native/React/Modules/RCTEventEmitter.m#L37-L65) may skip delivery, even with compatible code.

## Goals / Non-Goals
Show a possible relationship with both ends grounded in the same project. Do not infer native packages are enabled in the host build, emitters are active, wrappers have been invoked, or callbacks are reachable at runtime. Do not infer wildcard, dynamic or unrelated same-named emitters.

## Decisions
1. Pair by nearest RN package, literal event, expected native module and nonambiguous source identity on each platform. Require a recognized RN SDK import and registration evidence. For Android require a declaration of ReactPackage.createNativeModules returning the exact class through an admitted literal constructor pattern. For Objective-C require declared RCTEventEmitter subclass, SDK import and export macro.
2. On JS/TS require imported RN values and a stable module-level NativeEventEmitter binding to NativeModules.<Name>. A literal local function passed to addListener is a callback candidate. A parameter forwarded by a narrowly recognized subscription wrapper is not the eventual callback; edge only to the wrapper registration.
3. Publish typed `possible_event_callback` or `possible_event_subscription` with global-channel and source-site metadata, never a `calls` edge. Keep compiler-covered/ambiguous targets out even where one duplicate would otherwise disappear.
4. Iterate over admitted graph files only; honor manifest ancestry and no-source builds. Do not add a package runtime or source execution.

## Risks / Trade-offs
False negatives are expected for real projects using autolinking, factories, reexports, dynamic event names or a global emitter without a module handle. A literal event may also reach a listener registered with another module; that is not claimed impossible. A package-registration declaration does not prove installation/activation.
