# Declared TypeScript parameter-property calls

[Compiler and public navigation evidence](observed.json) for the exact six-file original same-name fixture and 15 distinct variants. The TypeScript **5.9.3** compiler reads explicit fixture filenames with `strict`, `noEmit`, no project scripts/plugins and no runtime execution. For every original call it records the declaring file/name, actual calling owner, line and UTF-16 column; SQLite and both public navigation directions must agree. Changing the relative module to a different application genuinely changes the target. An imported alias still resolves to its exact named declaration.

Scope is deliberately smaller than TS: non-derived/non-generic class, unambiguous directly imported named class, ordinary declared readonly constructor property, immediate single-return caller without explicit this parameter or control-flow narrowing, `this.field.method()` with zero arguments and a unique public nonstatic implementation. This is a declared type, **not** a guarantee about runtime objects. Never infer a call from an identically spelled method in another app. Mutable and optional cases may typecheck but are unsupported by this rule; diagnostic codes in the report distinguish an unsupported valid construction from a compiler error. The process does not load project scripts or run a compiler during normal indexing. Existing compiler-backed SCIP authority is preserved.

```sh
python3 -B verification/scoped_navigation/original.py ../upstream PATH_TO_CODEWEAVE /tmp/new-case-dir
python3 -B verification/ts_parameter_props/observe.py ../upstream PATH_TO_CODEWEAVE /tmp/new-case-dir /tmp/new-ts.json
cargo test --locked -p cg-indexer --test declared_receivers
```
