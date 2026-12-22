# Route evidence and resolution integration bodies

- **Fragments (28 of 113 frameworks.test.ts declarations):** 19 Python, 3 Play and 6 Astro. Unmodified assertions invoke the original API in the TypeScript lane; the second lane calls compiled `cg_indexer::route_candidates::inspect` and `cg_extract` path detection. No synthetic source imports, test-specific branches, or fake framework registrations. `GET` on an isolated `@router.get` is a syntax candidate **even when `router` is not bound**. The coordinates and unresolved reference spelling do not identify a runtime endpoint. 65 static expectation call sites are not 65 programs or runtime verifications.
- **Published project:** actual default CLI index + query and read-only persisted metadata/edge checks. Ordinary Python still needs source-proven package/instance, not a decorator spelling. Astro default file convention requires its own direct package.json, no alternate config, collision-free path pattern, and for JS/TS a named local exported function for an HTTP method. Version scope is ordinary unprefixed/tilde/caret three-part numeric registry versions or a lone wildcard, not aliases/workspaces/custom config. File-only page nodes are source navigation, not observed deployment. Stable regular-file identities are checked on Unix; other targets abstain from Astro publication. Play declares unresolved controller spellings, not calls. The tests never launch a web server or execute user configuration.
- **Resolution integration (separate 14 bodies):** the complete `Resolution Module > Integration Tests` group in pinned `resolution.test.ts`; the native lane uses real CLI index/status/callers plus persisted symbol/edge facts. Package-only framework detection, same-name resolution and type-occurrence gaps appear as raw red assertions; do not silently substitute correction controls or claim a full resolver port.

From the Rust repository, with the original's pinned Node dependencies installed:
```sh
cargo build --offline --locked -p cg-indexer --example inspect_routes
cargo build --offline --locked -p spannercg --bin codeweave
cargo test --offline --locked -p cg-indexer --test python_frameworks
python3 verification/framework_route_bodies/run.py ../upstream target/debug/examples/inspect_routes /tmp/fragments.json
python3 verification/framework_route_bodies/source_controls.py target/debug/codeweave /tmp/published.json
python3 verification/framework_route_bodies/resolution.py ../upstream target/debug/codeweave /tmp/resolution.json --strict
python3 verification/framework_route_bodies/mutate.py --root . --target target --output /tmp/route-mutants.json
```
`resolution.py --strict` intentionally exits nonzero while any literal body differs. Receipt files include source or binary identity. No performance, deployment, full-platform, or all-framework claims.

The compiled fault run reuses normal Cargo test-profile libraries as **read-only** inputs and compiles the baseline and each single fault into its own temporary directory, removed at completion. Run it against an immutable checkout/target for reproducibility. All six baseline tests passed, and the four named faults each failed their designated test. This is not a whole-program mutation percentage.

## Go HTTP, declared React and Python construction (phase 14)

`go.py` selects 14 additional complete pinned bodies (13 Go/GoFrame route syntax + 1 go.mod declaration, 23 static expectations). Their lexical route nodes cannot certify a receiver, installed module or deployment. Unbound fragments are not added to the indexed project. The integrated graph connects a plain literal net/http.HandleFunc registration to a compatible, same-file unshadowed Go function by a **reference**, not a direct call. It abstains on method/wildcard patterns (Go version/GODEBUG dependent), alternative receivers, alternate signatures, nested or conditional registration. Existing Gin/GoFrame graph wiring is separate.

`grounded.py` checks the real local CLI and uses standard-library in-process Go httptest (204 registered vs 404 missing, no listener) and Python runtime type and TypeError controls. Declared React evidence is limited to the nearest supported direct package owning an indexed JS/TS file; it does not prove installation, component use or deployment. Ordinary parameterless same-file Python construction points to a source class only when its niladic interface and binding are evident: wildcard imports, rebinds, custom allocation, inheritance, decorators, ambiguous bindings and unsupported signatures do not qualify. After a class is rebound to a variable, an ordinary reference to that variable is not a class construction. The OpenSpec change records where the actual receipts can be rerun. Use the same offline `inspect_routes` and `codeweave` builds above:

```sh
cargo test --locked --offline -p cg-indexer --test web_routes
python3 verification/framework_route_bodies/go.py ../upstream target/debug/examples/inspect_routes /tmp/go14.json
python3 verification/framework_route_bodies/grounded.py target/debug/codeweave /tmp/source-controls.json
python3 verification/framework_route_bodies/go_mutations.py --root . --target target --output /tmp/go-semantic-mutants.json
```

The phase-13 resolution receipt is historical. The phase-14 replay measures the **same 14** cases, not additional corpus coverage. The offline source controls need Python 3 and an installed Go toolchain; no application packages need installing.

## TS/JS routing (phase 15)

`js.py` selects 22 further **complete** pinned Vitest bodies (4 Express, 13 Nest, 5 React), 45 static expectation sites, disjoint from the previous 28+14. The explicitly selected SDK reads source *syntax*, with original UTF-16 coordinates: Express's last handler spelling, Nest HTTP/GraphQL/messages/gateways, JSX/data routes and simple Next-style default-exported pages. No unbound snippet is evidence of a deployed endpoint or a reliable call target.

Public indexing adds only direct, imported `@nestjs/common` controller + method decorations and explicitly imported React Router `createBrowserRouter` calls with direct literal arrays/objects, preserving existing JSX handling. These are source *references*. Same-name decoys, type-only/shadowed imports, spread/getter/computed/duplicate or competing component values, missing component exports and compiler-owned endpoints do not gain a guessed target. Nest publication requires a single supported class decorator and one supported method decorator: an additional decorator can replace a class, method, or metadata. GraphQL, messaging, WebSockets, and Express in this tranche are fragment candidates only. This is not a full Nest router/module/container or Next.js deployment interpreter. Nested data routes, loaders, index routes, custom config and route matching precedence are not inferred.

```sh
cargo build --locked --offline -p spannercg --bin codeweave
cargo build --locked --offline -p cg-indexer --example inspect_routes
cargo test --locked --offline -p cg-indexer --test react_routes
D=verification/framework_route_bodies
python3 "$D/js.py" ../upstream target/debug/examples/inspect_routes /tmp/js22.json
# Optional reproducible runtime verification, developer-only npm packages outside index root:
mkdir -p /tmp/codeweave-router-deps
cp "$D/phase15/runtime/"package*.json /tmp/codeweave-router-deps/
npm ci --prefix /tmp/codeweave-router-deps --ignore-scripts --no-audit --no-fund
python3 "$D/phase15/public.py" target/debug/codeweave ../upstream/node_modules/.bin/tsc /tmp/codeweave-router-deps /tmp/js-source.json
python3 "$D/js_mutations.py" --root . --target target --output /tmp/js-mutations.json
```

The independent public control invokes TypeScript on actual pinned framework type definitions, Nest decorator metadata, React Router browser history in jsdom, and the local Codeweave CLI on the same source. No listener, arbitrary indexed application execution by Codeweave, or live deployment. Only the test runner executes this specific committed fixture. A missing route returns the router's in-process 404. Removing the imports must remove all three published references, including after a warm reindex.

## REST declarations and Gin arity (phase 16)

`rest.py` selects 20 further unchanged framework bodies: Spring (Java and Kotlin), Axum/Actix, Laravel, Rails and ASP.NET. These test opt-in **syntax candidates**, not route registration, class resolution or runtime servers. For standalone fragments the wrapper is transient and positions are projected back into the original UTF-16 source for both route and reference. Dynamic/interpolated paths, unsupported syntax and unbound handler expressions are not guessed.

Separately, Java MVC project navigation links an imported single literal method mapping in a concrete, non-inheriting controller to its source method, and rejects stacked/unknown mappings, path placeholders resolved by configuration, ambiguous types, source vendor-package shadows and SCIP-owned files. This is not a classpath, handler registry or proof that Spring Boot loads a controller. The Gin correction distinguishes a grouped Go parameter declaration containing two string names from one string followed by variadic handlers.

```sh
cargo build --locked --offline -p cg-indexer --example inspect_routes
cargo build --locked --offline -p spannercg --bin codeweave
cargo test --locked --offline -p cg-indexer --test gin_chain
D=verification/framework_route_bodies
python3 "$D/rest.py" ../upstream target/debug/examples/inspect_routes /tmp/rest20.json
# Supply the three Maven Central org.springframework:{spring-core,spring-context,spring-web}:6.2.8
# jars in $JARS (expected SHA-256 verified before compilation). Application code is a local QA fixture.
python3 "$D/phase16/controls.py" target/debug/codeweave "$JARS" /tmp/rest-source.json
python3 "$D/rest_mutations.py" --root . --target target --output /tmp/rest-mutants.json
```

The optional `--baseline <pre-fix CLI>` on controls.py demonstrates the wrong Gin route before the fix. Java reflection checks concrete official annotation metadata only; Go actually compiles and executes both setup functions. No listener or external application is started.
