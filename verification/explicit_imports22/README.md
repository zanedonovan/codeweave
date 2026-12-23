# Explicit import inventories and declared source module trees

The 22 complete test declarations (45 static `expect` sites) are pinned to
SpannerCG `0be8aa41994daa80a3f2262bed4c6ff12dc4494b`. The [runner](run.py)
binds both results to test file, title, source line and source/adapter/program
hashes. It requires each running test to reach assertions.

**Eight are real projects.** Unchanged tests create workspaces, build a local
SQLite index through the public CLI and check graph navigation. On the .63
binary [baseline](baseline.json) **2/8** passed: dotted Python import (5908)
and C++ inheritance (3226). The baseline did **not** have the import inventory
SDK; its fourteen reference-only rows have `rust:null`, not failed native
assertions. Do not compare 2/8 to a result out of 22 as a single fraction.

On [frozen .64](candidate.json), **6/8 matched projects pass** (four repairs,
zero lost). All **14/14** native inventory tests pass: **20/22 native vs 22/22
reference overall**. Both genuine raw differences are the invalid Django and
undeclared Rocket inputs below. Product commit
`238c6e66bca5a30580731097460a3cdf43a89239`, tree
`604f12ff258b59ef9e28e6046b7febc8416aaf97`.

The [compiler observations](compiler-controls.json) include source hashes,
actual libclang call/definition USRs and JVM descriptors. In the
[unchanged five-file archive migration](unchanged-upgrade.json), .63 had no
calls from the parent to the two distinct same-named Rust functions; .64
republished and matched fresh at both exact call sites. Its second sync
reused all five raw files without publication. [Five historical source
controls](historical-controls.json), including the deliberately unanchored
`from foo`, are a replay, not five new original bodies.

**Fourteen are catalog/source API tests**, not end-to-end graphs. Four exercise
relative TypeScript paths or Python/TypeScript source import mappings; ten use
the original fixed JVM catalog inputs. The adapter asks the native SDK for a
specific lookup key before consulting each supplied catalog and passes the
returned nodes back to the SDK; it does not fabricate edges or scores.
`cg_indexer::import_catalog` exposes the same explicit inventory primitives
used by the indexer's source resolvers. The SDK's verdict does not validate a
dependency or classpath. Source-free FQN lookups and successful Kotlin/Java
compilation in a separate controlled classpath are different pieces of evidence.

| Original project (line) | What can be established |
|---|---|
| Python (5962) | The importing module sits in the named regular checkout package; every ancestor has an inert initializer and the admitted inventory has only one sibling target. A sibling package's same-basename target is not a match. CPython selects the same module. Changing the initializer to supply the attribute retracts the edge in both warm and fresh indexes. No assertion about an arbitrary `PYTHONPATH`, packaging hook or deployed environment. |
| Rust (6373, 6408) | Plain module calls with a single possible file under each literal `mod` declaration, rooted at checkout `src/lib.rs`, no Cargo identity inferred. Arity, item visibility, configuration, module ties and covered files checked. Independent `rustc --edition=2021 --crate-type=lib --emit=mir src/lib.rs` accepts both originals. Metadata says `conditionalRoot`, not verified build configuration. |
| C++ (2809, 3226) | For 2809, libclang locates the same method USR for the call and its out-of-line definition across two translation units. For 3226 it recovers the five canonical/primary base declarations, including `CRTPBase<App>` and the mixed base list. These are compiler observations for a controlled C++17 configuration. |
| Django (5935) | The literal sources pin Django 4.0, which removed `django.conf.urls.url`. Actual import raises `ImportError`; no runtime mount can be established. With the source changed to `django.urls.re_path`, Django resolves `/app/` to `app.views` and Codeweave exposes the included file. This is **not** a raw pass. |
| Rocket (6438) | `rustc` rejects the original's undeclared `rocket`, `routes!`, `catchers!`. The indexer does not guess macro expansion by name. |

### Replay

```sh
cargo build --offline --locked -p cg-indexer --example inspect_imports -p spannercg --bin codeweave
cargo test --offline --locked -p cg-indexer --lib import_catalog::tests
cargo test --offline --locked -p cg-indexer --test rust_modules
B=target/debug
python3 verification/explicit_imports22/run.py ../upstream "$B/codeweave" "$B/examples/inspect_imports" /tmp/import-bodies.json
python3 verification/explicit_imports22/compiler.py ../upstream "$B/codeweave" "$B/examples/inspect_imports" "$QA/django40-wheels" /tmp/import-compilers.json
python3 verification/explicit_imports22/upgrade.py "$OLD63_CLI" "$B/codeweave" /tmp/import-migration.json
python3 verification/import_bindings/controls.py ../upstream "$B/codeweave" /tmp/historical-import-controls.json
```

Compiler checks use CPython 3.12, three SHA-256-pinned official PyPI
wheels (Django 4.0, asgiref 3.8.1, sqlparse 0.5.3), rustc 1.100.1, libclang
19, the upstream-locked TypeScript 5.9.3, the JDK 21 compiler/disassembler,
and the official [Kotlin compiler 2.2.21 zip](https://github.com/JetBrains/kotlin/releases/tag/v2.2.21)
(SHA-256 `a623871f1cd9c938946948b70ef9170879f0758043885bbd30c32f024e511714`;
extract its `kotlinc/lib` JARs under `$QA/kotlinc22`). These are **QA-only**.
No user project initialization code, build commands, repository-supplied
compiler flags, or runtime services are used to index. The test runner executes
only the pinned fixture bodies; compiler checks use tightly limited literal
fixture projection or verifier-authored controls. Earlier import/SCIP/affected
tests and this report's positive/negative controls do not add new original
sites to the 22.
