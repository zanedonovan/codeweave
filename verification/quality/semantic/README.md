# Additional exact source corrections

This verifier is **not a category allowlist**. Five relationships from four byte-pinned projects are eligible only if all positive and negative controls pass in fresh public-CLI and graph reads of the literal plus deliberately changed source. Each missing claim is pinned by both natural node identities (file, kind, name and line range) and direction/kind; the entire reference-domain edge sets and input hashes are fixed. Full membership, counts, relaxed counts and the raw's available missing witness must agree with the separate raw measurement. Unknown or extra misses are never admitted. The legacy three-source verifier and all raw gates remain intact.

|Exact case|Why upstream's claim is not the source contract|Live discriminating control|
|---|---|---|
|Spring interface `UserService.toLogin`|The bodyless interface method does not call the implementation. A reverse override and a BO call to the declared method are different facts.|Remove only the implementation's explicit `implements`: the override disappears; the BO call survives.|
|Spring `@Value`|Only `app.retry-count` exists in the properties file. Spring documents that a camelCase placeholder does not select the kebab-case property in that direction. [Spring Boot documentation](https://docs.spring.io/spring-boot/3.3/reference/features/external-config.html)|Replace the placeholder by its canonical spelling; its reference appears.|
|Kotlin `CallerB.b` (two relationships)|Its import names `beta.Bar`. Both its constructor and method target beta, not alpha.|Change only CallerB's import to alpha. Both targets switch to alpha, while the old beta bindings disappear.|
|React Native Fabric `MyView`|The typed JS specification alone does not register an arbitrary UIView as its native implementation.|Provide an explicit iOS component-provider mapping to a differently named class and the proper React base. The codegen/native implementation relationship appears; a direct call does not. [React Native Codegen](https://reactnative.dev/docs/the-new-architecture/using-codegen)|

Results on **frozen e75ebbb**, not a future candidate: [new observations](e75-observed.json), [complete decision](e75-decision.json). The literal gate is still red. The semantic gate remains red with 17 additional overlapping project/domain findings after the existing three and the five new relationships. It does not certify actual framework deployment or exhaustive correctness.

A trial of corrected native registration examples was also insufficient to admit five other literal relationships. The Expo literal is missing the exact Android method, and the legacy RN literal is missing the exact Objective-C method, as seen in the [actual declaration lookup](e75-unresolved-declarations.json). Negative edges alone cannot establish that their endpoints were indexed. gRPC, HOC/router navigation, three RN event fixtures and a real Vuex action edge were not admitted by this policy. See the [complete individual source review](../e75ebbb/RESIDUALS.md).

Run the existing strict candidate path, `run_source_truth.py`, or reproduce these controls alone:
```sh
python3 verification/quality/run_semantic_pairs.py /path/to/built/pinned/upstream /path/to/codeweave --out /tmp/semantic.json
python3 -B -m unittest discover -s verification/quality -p test_semantic_policy.py
```

See the [subsequent JSX, native and gRPC controls](navigation.md) for additional individually qualified relationships. The historical e75 result above is unchanged.
