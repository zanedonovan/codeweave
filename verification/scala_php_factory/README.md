# Which factory result supplies the member?

The pinned full-body runner executes both backends. This per-slice receipt is from the measured development binary; compare with the next independent immutable-product report for release evidence. Its Scala/PHP subgroups improved from **2/6 to 5/6** on native Rust (original **6/6**); these are six of the total 70, not extra cases. `observed.json` binds the measured candidate binary, original and runner. Static declarations and call sites do not prove an execution.

| Original line | Source-specific result |
|---:|---|
| 3581 | PHP: cross-file, same-directory and namespace, explicit public static method returning exactly `self` on a unique named class. The outer nonstatic public method and literal argument shapes match. |
| 3595 | An unrelated class is not the factory result. |
| 4135, 4176 | Scala: an object explicitly returns a local type; a directly declared method or a concrete implementation from one local supertype supplies the member. |
| 4157 | The title says case class, but **the literal says ordinary `class Point`**. No language version is provided; Codeweave leaves it unresolved. |
| 4199 | No member on the result/ancestry means no unrelated-member edge. |

**Compiler check, no fixture execution.** The compiler driver extracts the unchanged source literal directly from Git at the pinned revision. Scala 2.13.16 rejects it (`not found: value Point`); Scala 3.3.8 emits classes. Both accept the one-keyword `case class` control, which Codeweave also resolves. See the [Scala 3 constructor proxy rules](https://docs.scala-lang.org/scala3/reference/other-new-features/creator-applications.html) and `compiler-observed.json`. This is a witness on two explicit versions, not an assertion about every Scala version.

```sh
cargo test --locked -p cg-indexer --test scala_php_factory
python3 verification/resolution_bodies/run.py ../upstream target/debug/codeweave whole.json
python3 verification/scala_php_factory/slice.py whole.json six.json
python3 verification/scala_php_factory/mutate.py --root . --target target --output mutations.json
python3 verification/scala_php_factory/compiler.py ../upstream /path/to/verified-jars compiler.json
```

Compiler artifact coordinates, upstream URLs and SHA-256 values are in `compiler-jars.json`; the driver rejects changed files. Supply Java 21 or compatible. No network or Scala dependency at normal Rust indexing time. Local source heuristics do not load dependencies or run application code. PHP aliases/imports, inherited or magic/dynamic dispatch, inaccessible members, unsupported argument forms, and non-adjacent provider files are outside this subset. Scala imports/complex patterns, implicit conversions or a versionless plain-class constructor proxy are not guessed. Native tests exercise package-local type shadowing, inaccessible declarations, case collisions, warm edits, and authoritative SCIP on both endpoints. Six selected mutation checks are not a general accuracy score.

## Exact source with explicit build settings

On Unix, the local index can use one root-level `build.sbt` consisting solely of a literal assignment: `scalaVersion := "3.3.8"`, for example. It supports root-level Scala sources with a single visible simple constructor, no competing companion/apply, value shadow, compiler ownership or conflicting build configuration. It does not evaluate sbt, choose versions from a subproject, follow a settings symlink or interpret Scala CLI options. Claims describe the observed setting, not which runtime a user invoked.

The [versioned public CLI receipt](versioned-observed.json) keeps the exact #4157 bytes unchanged while one repository is indexed repeatedly: no setting → no link; 3.3.8 → `Main::run` calls `Point::dist`; 2.13.16 → no link; removed setting → no link. The true case class then works on Scala 2. No case acquires `Other::dist`. Two [selected mutations](dialect-mutations.json) demonstrate that tests reject using Scala 2 as evidence or accepting competing build definitions.

```sh
cargo test --locked -p cg-indexer --test scala_build_setting
python3 verification/scala_php_factory/versioned.py ../upstream target/debug/codeweave versioned.json
python3 verification/scala_php_factory/mutate_dialect.py --root . --target target --output dialect-mutations.json
```

This controlled difference does not change the raw upstream fixture's failed original assertion.
