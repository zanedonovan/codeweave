# Typed event dispatch: raw bodies vs source evidence

The 23 selected upstream tests (80 static assertion sites) run unchanged. Twenty-two already had weaker projected-edge observations; only the Kotlin test had no prior paired observation. The SQLite adapter projects actual scoped nodes and edges, including each edge's own metadata. No edge kind, qualifier, event type or synthesizer name is remapped. Upstream tests that do not attest a runtime deployment are not treated as deployment checks.

**A wrongly credited edge.** On Spring 6.2.8, the exact original *six-file* source set fails javac: `LegacyListener.java:3:53: compiler.err.not.within.bounds: shop.OrderCancelledEvent, E`. The legacy interface is `ApplicationListener<E extends ApplicationEvent>`. An `@EventListener` method has a different contract and can receive an ordinary payload. Removing only the invalid legacy listener lets all annotation forms compile. Giving the cancelled event a verified two-hop superclass leading to Spring's `ApplicationEvent` also compiles. The typed and erased `onApplicationEvent` descriptors are present in that output. No application context, project hooks, event dispatch, transactions or HTTP servers are run.

The native graph requires a unique class chain (32-hop cap) in the same conventional Java source root, with appropriate name, visibility and method signature. Unsupported classpaths, generic parent syntax, compiler-owned hierarchy nodes and ambiguous rows are not guessed. The retained legacy `calls` graph category is a *possible* source dispatch with `listenerContract`, `deliveryVerified:false` and `registrationVerified:false`. The compatibility `registeredAt` field denotes the publication site, not a bean registration. General compilation and dependency wiring cannot be inferred by this profile.

The four-edge raw matrix and the complete Spring assertion deliberately **lose one previously credited expectation** on the unchanged input. Only `OrderService.cancel → LegacyListener.onApplicationEvent` retracts; the other three literal edges and the corrected four still have exact endpoint/kind evidence. This change does not revise or exempt the existing 81-case release gate. The Kotlin raw source observation similarly does not invent a configured build target. A **separate** Kotlin 2.2.21 invocation with explicitly declared common sources compiles a matched JVM target and rejects a mismatched actual declaration.

## Reproduce

Use the pinned upstream tree with its reference dependencies installed. The old CLI must be epoch .65, the current CLI the new frozen product. Build native tests normally, not with a modified production checkout.

```sh
python3 verification/framework23/run.py "$UPSTREAM" "$CLI" raw.json
python3 verification/framework23/public.py "$OLD_CLI" "$CLI" public.json
python3 verification/framework23/matrix.py "$UPSTREAM" "$OLD_CLI" "$CLI" matrix.json
python3 verification/framework23/compiler.py "$SPRING_JARS" "$KOTLIN_HOME" "$UPSTREAM" compilers.json
cargo test --locked -p cg-indexer --test spring_events
python3 verification/framework23/mutate.py "$PWD" "$PWD/target" mutants.json
```

Compiler inputs: official Maven Central `org.springframework:spring-context`, `spring-core`, `spring-tx` version **6.2.8**; filenames `<artifact>-6.2.8.jar` under `$SPRING_JARS` with SHA-256 pins in `compiler.py`. `$KOTLIN_HOME` is the official Kotlin 2.2.21 compiler distribution. No network is needed by these commands. The source-qualified checks are complementary measurements; they do not overwrite raw assertion outcomes.
