# Declared Java field receiver

```sh
cargo test --locked -p cg-indexer --test java_wiring
python3 verification/java_fields/check.py target/debug/codeweave /tmp/java-fields.json
python3 verification/framework_route_bodies/resolution.py ../upstream target/debug/codeweave /tmp/resolution.json
```

[Compiler/source control](compiler-owner.json): compile with javac 21 and annotation processing disabled, inspect class files with javap, and compare the emitted symbolic invokevirtual target against the indexer's callers/callees/impact. The literal field is uninitialized. The graph points to the method on its imported, declared type, **not an implementation observed at runtime**. No class or application is executed. Initialization, retargeting the import to a same-named neighbor, rejected private or wrong-parameter destinations, and restoration are separate cases. Equality of static target is not a classpath proof for unrelated external projects.

The native tests include source/target compiler-owned documents, same-FQN duplicate class, marker-only changes, shadow, overload and a competing String. Supports ordinary private instance fields, one exact ordinary imported class and one string literal argument. No wildcard imports, arbitrary classpath, method-overload selection or DI. A manifestless source forest is restricted to package-aligned conventional src/main/java roots sharing their parent. With Maven/Gradle markers both ends must belong to the same recognized build scope; different real modules remain unlinked without dependency evidence.

[Unchanged 14-body reference and Rust comparison](resolution-owner.json): both pass #1372. Rust rises from 11/14 in the pre-Java phase14 slice to 12/14 here. The two remaining literal C# cases are still failures, not waived. These are development binary receipts, with SHA-256 inside each, not a substitute for the final immutable workspace's integrated QA.
