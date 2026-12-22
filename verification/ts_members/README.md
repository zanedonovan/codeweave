# Imported TypeScript static methods and callable type properties

```sh
cargo test --locked -p cg-indexer --test esm
cargo test --locked -p cg-core --test navigation_contract
python3 verification/ts_members/check.py ../upstream target/debug/codeweave /tmp/ts-compiler.json
python3 verification/framework_route_bodies/resolution.py ../upstream target/debug/codeweave /tmp/ts-resolution.json
```

[Actual TypeScript 5.9.3 checker and CLI receipt](compiler-owner.json): direct static implementation and structural function signature with precise UTF-16 call coordinates; type-only imports rejected in value position, access/arity/type restricted, namesake shadows and retarget/restore. No JavaScript or user test code is executed by the checker. The compiler can return a speculative signature even for ill-typed calls; the negative control therefore requires its actual diagnostic, not just a missing checker result.

[Unchanged 14-body integration group](resolution-owner.json) is a repeat of the phase-13 group, **not fourteen newly linked bodies**. The pre-Java candidate passed 11/14, including formerly failed #1068/#1312, vs previously 7/14. For a structural call the public callers, callees, impact and local SDK edge report `declared-signature`: this is the annotated member declaration, not a particular implementation or runtime observation. Explore does not promote these rows to concrete test execution witnesses. The native source profile intentionally omits barrel indirection, declaration-merging, arbitrary local values, .d.ts implementations, generics, control-flow narrowing and dynamic monkey-patching analysis; only ordinary compatible literal parameters are modeled. Unsupported profile for scoped sync requires explicit full publication.
