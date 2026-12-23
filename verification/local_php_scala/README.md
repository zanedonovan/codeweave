# Resolve explicit local receivers without merging namesakes

The exact same 32 upstream invocations (12 distinct test declarations) that passed 15/32 on the [previous native candidate](../local_nominal_receivers/after.json) now pass 20/32. The reference passes 32/32. Nothing was added to the upstream-test denominator. The old paired harness preserves `new_declaration_sites:3` from the cohort’s first use in phase 17; **none are new here**. Compared by title and parameter origin, the five repairs are PHP `$x = new T` and Scala `val x = new T` (#1970), PHP’s declared parameter (#2074), and translation-unit-local C++ instance and qualified static calls (#1610 and #1716). The other twelve raw outcomes remain failures, including the inaccessible C# literal. Do not equate this targeted comparison with total language coverage.

* **PHP:** accept an explicit constructor assignment immediately followed by the returned method invocation, or a method call on the sole ordinary named class parameter. Match the exact variable spelling, declaration scope and source site. The authentic PHP 8.4.27 runtime reflects only the pinned benign test fixtures; one real subclass overrides the method and returns 9, so the public graph labels the declared method `possible-virtual`, not a proven runtime target.
* **Scala:** match explicit `val x = new Logger(); x.log()` to a unique accessible niladic definition. Withhold on mutable or shadowed bindings, imports/type aliases the profile cannot prove, private or overloaded declarations, or compiler-owned source. Genuine Scala 2.13.16 and 3.3.8 bytecode each declares the same symbolic `invokevirtual` target. A mutable binding can still compile; this heuristic deliberately abstains.
* **C++:** use one translation unit’s source identity, order of declarations, exact local object or explicit qualified type, staticness, an accessible unambiguous inline definition, and the actual call span. Do not bind globally or across arbitrary preprocessing contexts. The two unchanged fixtures have incompatible definitions of the same class in separate translation units. The evidence is for **each translation unit independently**; libclang gives the expected referenced declaration and call coordinates. The original source is not certified as an ODR-valid linked program. The corrected distinct-class variants are separately compiled and relocatably linked with GCC; none of those C++ programs is executed.
* **Existing Rust guards:** compare real `cargo check` outcomes when a local renamed dependency belongs to normal vs dev dependencies, an explicit test or feature-gated bin, and an unresolved package; compare real rustc MIR and diagnostics for a concrete factory, wrong return wrapper, unbound generic and lexical type shadow. The public CLI is checked after each edit against a fresh database. The live repository test also asserts the current two `walk` and one `walk_scoped` use. The original frozen public checkout’s three distinct historical sites remain measured separately.

Reproduce with verification tools outside the runtime dependency tree:

```sh
cargo test --locked --offline -p cg-indexer --test scala_php_factory --test cpp_links --test rust_modules --test factories
cargo build --locked --offline -p spannercg --bin codeweave
cargo build --locked --offline -p cg-core --features verification-probes --example graph_query_probe
cli=target/debug/codeweave
sdk=target/debug/examples/graph_query_probe
python3 -B verification/local_es_calls/paired.py "$UPSTREAM" "$cli" /tmp/paired.json
python3 -B verification/local_php_scala/check.py "$UPSTREAM" "$PHP_DEBIAN_FIXTURE" "$SCALA_JARS" "$cli" "$sdk" /tmp/php-scala.json
python3 -B verification/local_php_scala/translation_units.py "$UPSTREAM" "$cli" "$sdk" /tmp/cpp.json
python3 -B verification/local_php_scala/rust_guards.py "$cli" /tmp/rust.json
```

The PHP observer validates pinned Debian package hashes (see [the Drupal fixture setup](../drupal/README.md) for the verification-only runtime); both Scala compiler classpaths are derived from [the pinned jars](../scala_php_factory/compiler-jars.json). The C++ observer uses libclang 19’s C API and GCC; the Rust observer never runs its input programs. These compilers are verification-only. Owner observations from one CLI digest are [the raw 32](after.json), [12 PHP/Scala source variants](compiler.json), [16 C++ per-translation-unit observations](translation-units.json), and [ten Rust fixture variants](rust-guards.json); the four relevant native test binaries passed 38/38. Coordinates, repository-scoped SQLite queries, reverse edges, the native SDK and fresh/warm snapshots are checked directly. The independent all-workspace report, not this developer receipt, identifies coverage and the final release candidate.
