# Member and annotation evidence

The 30 unchanged, individually identified TypeScript test bodies in `result.json`
run through the pinned upstream and through either Codeweave’s Rust source API
or its actual CLI against a fresh SQLite archive. Read-only SQL and graph
readback expose the native results. No synthetic node or edge is returned by
the adapter. Baseline: 21/30; candidate: 22/30. The original passed 30/30.
The candidate passed all 11 source API bodies and 11/19 complete published
project bodies, not every member call assertion in these suites.

The newly passing ArkTS test links `Text(...).titleStyle(24)` to the same-file
`@Extend(Text)` declaration. It does not link a decoy width or height; this
is a static possible navigation, not observed rendering. ArkTS package
barrels, state changes, events and router dispatch still account for five
failed bodies. A bare unimported React helper, Zustand store members and the
combined Lombok accessor-call suite also remain raw failures.

`controls.py` is separate from unchanged bodies. It compiles authored Java
sources with processing disabled, then with the explicitly selected official
Lombok 1.18.42 processor, and inspects classfiles with javap. Programs under
analysis are never run. Two distribution URLs returned the same pinned JAR
digest (recorded in the receipts); the JAR is not vendored or a dependency
of Codeweave. Among the observable differences:

* A local or unrelated Getter annotation has no getter in bytecode or the
  corrected published graph. A written getter is still a written declaration.
* A provider-bound source model is labeled `processorVerified: false`. Real
  processing adds `getValue()` in the default configuration, but not without
  the processor. A fluent config creates `value()` instead. Adding/removing
  that config or a checked-in source provider invalidates projections even
  with warm cached source records. No config contents are retained or read by
  the indexer. A source-only index cannot prove an external build classpath or
  processor identity; it deliberately abstains on additional configurations.
* Returning `Thing.builder()` where `Thing` is required is a javac error.
  Returning `Thing.builder().value(1).build()` compiles. This independent
  witness does not turn the unchanged, still-failing combined test green.

Reproduce from the Cargo workspace (requires an installed, built reference,
the JDK compiler and javap modules, a preverified external processor JAR, and
the indicated binaries):
```sh
python verification/member_ownership/run.py ../upstream target/debug/codeweave \
  target/debug/examples/c_family_probe target/debug/examples/graph_query_probe /tmp/member-result.json
python verification/member_ownership/controls.py target/debug/codeweave "$LOMBOK_JAR" /tmp/member-controls.json
python verification/member_ownership/mutate.py /tmp/member-mutations.json
```

The 260-row historical raw oracle is independent: 245 exact, 15 unchanged
signed discrepancies. Three independently compiled selected faults in provider
authentication are each killed by a behavioral negative; this is not a
whole-program mutation score.
