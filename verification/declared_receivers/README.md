# Declared receiver checks (phase 9)

These are source facts for navigation, not observed runtime calls. See the [complete original resolver bodies](../resolution_bodies/README.md), [baseline compiler control](../quality/8407636/go-multivalue.json), and OpenSpec changes [Pascal/Go](../../openspec/changes/ground-pascal-and-unpacked-go-receivers/) and [C++](../../openspec/changes/ground-cpp-factory-consumers/).

* **Go:** the literal original #4043 is not a valid single-value selector. The corrected first local in `f, err := With(Config{}); if err == nil { f.Build() }` has a declared type. The port verifies a direct, same-file, non-generic function, a concrete first slot and built-in-error second slot, niladic or matching empty typed composite argument, and a unique niladic method. A sibling package declaration can veto a candidate; rebinding and competing scopes do not create calls. Named results, cross-file proof paths, implicit interface methods and arbitrary arguments are not inferred by this slice. No guarantee that the value is non-nil or the branch runs.
* **Pascal:** same-unit concrete class/method and return-type links include explicit constructors, bounded typed casts, niladic class factories, and typed local/formal receivers in statement position. Case is folded. Strict access, overload/property conflicts, conditional code and opaque scopes withhold the link. A buffer lacking only the unit terminator is processed only if adding that suffix produces a completely clean syntax tree, and only its original complete bodies and coordinates count. The incomplete original is not claimed compilable.
* **C++:** class identity comes from a directly quoted local header shared by caller and unique out-of-line implementation. A signed return shape and access distinguish value/reference, pointer and a narrowly recognized standard-library `std::make_unique<T>()`. Only plain classes, named niladic factories, and literal supported arguments are accepted. The initial straight-line expression after typed local declarations is checked; unsupported statements, overloads, unmodelled multi-include sources and compiler-owned intermediate files can cause abstention. Includes named `<memory>` and `<string>` are source evidence consistent with standard C++ headers, not verified installation/build flags. No general C++ overload, namespace, macro or virtual dispatch resolution.

Reproduce with a built upstream checkout at `0be8aa41994daa80a3f2262bed4c6ff12dc4494b`, a C++17 compiler and an actual Go toolchain on PATH:

```sh
cargo test --locked -p cg-indexer --test declared_receivers --test cpp_factory_consumers
python3 verification/declared_receivers/compiler.py ../upstream cpp.json
python3 verification/quality/8407636/go_multivalue.py ../upstream target/debug/codeweave go.json
python3 verification/resolution_bodies/run.py ../upstream target/debug/codeweave full-70.json
python3 verification/declared_receivers/mutate.py --root . --target target --output mutations.json
```

[Go compiler + both CLIs](go-compiler.json) bind the two source digests separately. [Five actual compiling mutations](go-pascal-mutations.json) changed only an isolated copy of the `98e26a0` indexer. The mutation named `go-ignore-compiler-ownership` short-circuits the whole final publication predicate, not just its SCIP conjunct; both the ownership and the ambiguity test failed. The other four independently change the binder count, argument types, strict access, and cast argument type. These are selected tests, not exhaustive mutation or code coverage.
