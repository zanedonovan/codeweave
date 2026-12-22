# Java static-factory dispatch

Two complete, unmodified upstream Vitest groups exercise six behaviors on both backends. The comparison uses the [resolution-body adapter](../resolution_bodies/README.md): actual Codeweave CLI indexing and the stored incoming graph, never a JS resolver. These six cases are **part of** the 70-case resolution-body report, not six additional cases.

| Original body (resolution.test.ts line) | What its assertions require |
|---:|---|
| 3616 | `Foo.getInstance().bar()` belongs to Foo, not a same-name decoy |
| 3635 | A factory taking a locally constructed config yields its declared target |
| 3654 | A missing result member must not fall through to an unrelated type |
| 3881 | The declared result inherits its method from a local superclass |
| 3900 | The result inherits a local interface default implementation |
| 3917 | No declaration on the supertype chain means no unrelated-member edge |

Rust passed **2/6 before** (the negative cases). The [candidate receipt](candidate.json) records the source revision, exact executable and both lanes. Compare the same six declaration lines in the [full baseline](../resolution_bodies/baseline.json). Extra native controls cover UTF-16 sites, warm removal/rebinding, type/value shadows, illegal ancestry, abstract overrides, arrays, overloads, duplicate types in different files, and SCIP ownership.

```sh
cargo build --locked --bin codeweave
cargo test --locked -p cg-indexer --test java_factory
python3 verification/java_factory/pairs.py ../upstream target/debug/codeweave receipt.json
python3 verification/java_factory/mutate.py --root . --target target --output mutations.json
```

This conservative resolver recognizes explicit local static factories with a local simple declared result, unambiguous ancestry, and a zero-argument outer method. Argument-taking factories require type-matched, locally constructed inputs. A method edge is a declared, heuristic target, not a claim about a dynamic subclass or a JVM execution. It does not resolve a Java classpath, overload set, multiple inheritance paths, generic substitution, or cross-file factories.
