# Registry dispatch

These are static **candidate** call edges, not observations of runtime dispatch. Each includes the registration location and `heuristic` provenance. SCIP-covered files are excluded as either endpoint.

* **JavaScript/TypeScript:** a class field contains two or more statically keyed constructor entries. A method of the same class constructs `this.field[param]` and invokes a named instance method. Resolve only directly named value imports from an unambiguous relative module and a directly exported named class. Computed keys require a local constant object's string-valued members. External packages, barrel exports, dynamically assembled registries, unknown keys and statically addressed entries are not resolved here.
* **Swift/Kotlin:** a typed callback collection is iterated and its element is explicitly invoked in a trailing lambda. A method of the same class or an unambiguous, explicitly named relative class registers a known closure via direct append/add or the supported Swift protected write form. The local scope is limited to the same directory and, for Kotlin, the same package declaration. Build-target membership, execution order, conditional registrations, aliases, extensions and arbitrary dataflow are not inferred.

Run `cargo test -p cg-indexer --test registry_dispatch`. For a built original at the pinned revision and a Rust binary, run `python3 crates/indexer/verification/registry_probe.py --upstream /path/to/original --binary target/debug/codeweave --output /tmp/registry.json`. [The recorded run](registry-probe.json) is a five-edge comparison on two original source fixtures. The Kotlin case and negative controls are additional local tests, not part of that number.

## Redux Toolkit

`redux-thunk` edges join a source `createAsyncThunk` constant to a dispatched thunk constant. The factory must resolve to a direct runtime import from `@reduxjs/toolkit`, and the called dispatcher must be bound by the second payload-creator parameter, including a destructuring alias or `api.dispatch`. Local declarations, imports, and re-exports resolve to a verified thunk identity; another file's like-named function is not a fallback. The supported syntax is a module-level const, literal action prefix, inline callback, and direct `dispatch(otherThunk(...))`. The bridge does not interpret middleware, helper wrappers, dynamic actions or nested callback execution.

Run `cargo test -p cg-indexer --test redux_thunk` for the chain and negative controls. The paired original fixture is independently reproducible with `registry_probe.py --family redux-thunk` and the same binary/upstream flags above. [Recorded comparison](redux-probe.json): two tagged edges, both matched, no extras.

### Spring application events (Java)

A `calls` candidate links a direct `ApplicationEventPublisher.publishEvent(new E(...))`
to a method with Spring’s event-listener annotation (including the transactional variant)
or `ApplicationListener<E>.onApplicationEvent(E)`. Resolution requires a typed field
or parameter, a unique in-repo event declaration and unambiguous owner classes. Store
and display this as a static *possible* call, not proof of bean registration, event
handling, or transaction outcome. A local `publishEvent` method is not enough.

The resolver intentionally skips wildcard/static imports, unknown external event types,
owner inheritance/generic or nested types, conditional or compound annotation values,
deferred lambdas, unsupported complex constructors and fan-outs above 64. SCIP-covered
endpoints are not overridden. The original fixture has four links across six Java files;
`registry_probe.py --family spring-event` compares exact tagged endpoints and call sites.
