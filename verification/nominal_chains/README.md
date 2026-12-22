# Nominal receiver chains: source navigation, not observed dispatch

This change handles a closed subset of three languages. On the exact pinned original `resolution.test.ts` it recovers two Swift and five Dart bodies. It intentionally does **not** make two C# originals pass: another class may not call an unqualified default-private class member. Using the literal fixtures to reward such links would encode a wrong answer.

| Language | What the indexer establishes | Guard examples |
| --- | --- | --- |
| Swift | An unambiguous declared static method returning a local class, or a supported accessible initializer; the destination is the class's declared instance method. | Label and nominal argument, available zero-argument initializer, visibility, owner isolation, conflicting extension or overload. Unknown imports and generics abstain. |
| Dart | Declared return of an explicit local static function or the type promised by a named factory, followed by an instance method (including a single unambiguous local extends chain). A supported unnamed generative constructor produces an instantiation link to its class. | A factory may return a subtype or cached object, so it is not an allocation witness. A wrong or shadowed constructor, type or parameter suppresses inferred links. Receiver expression support is limited to the measured selector forms in expression statements. |
| C# | An applicable, visible static factory with an explicit same-file nominal result and a visible instance member. Private is allowed inside the declaring class, not from an unrelated class. | An ambiguous overload, method shadow, inaccessible member or unproved enclosing type blocks the inference. No attempt to model arbitrary assemblies, inheritance, protected forms or extension methods. |

The supported source class set must be unambiguous within indexed files of that language. The conservative duplicate check may suppress unrelated packages or independent projects. Selected compiler-owned files are not supplemented. These are source-evidence links with `runtimeVerified:false`; the graph's existence is not proof of dynamic dispatch or even that an arbitrary application builds.

## Evidence

- `whole70.json`: the unchanged 17-suite/70-body runner on original commit `0be8aa41994daa80a3f2262bed4c6ff12dc4494b` and the explicitly hashed combined working binary. The original passes 70. This snapshot passes 61, including each of our seven Swift/Dart positives. Two private-access C# cases still fail their literal assertions; assertions were not removed, patched or recounted. Other owners' passes on this combined snapshot are **not** attributed to this slice. Later integrated candidate receipts take precedence.
- `navigation.json`: 17 datasets, frozen `8407636` vs candidate. The runner reads real, file-scoped CLI `callees`, and `impact` for the Dart class creation; it selects typed edges, qualified endpoints, source ranges and columns (not text similarity). Raw and singly-repaired C# retain decoy negatives; only making both methods accessible yields the expected call.
- `csharp-compiler.json`: actual Mono C# 6.12.0.199 library compilations. Both exact raw sources failed with **CS0122** at line 7:22. Exposing only the factory reveals **CS0122** on the instance method instead. Exposing both methods compiles. Test as a library: a missing application entry point must not count as evidence. These tests do not compile Swift/Dart. Microsoft's [accessibility documentation](https://learn.microsoft.com/en-us/dotnet/csharp/programming-guide/classes-and-structs/access-modifiers#class-and-struct-accessibility) confirms the default.
- All literal input samples (not the two explicitly accessible C# variants) were extracted from the pinned MIT reference. `cargo test --locked --offline -p cg-indexer --test nominal_chains` additionally exercises warm edits, cross-file duplicates, Unicode locations, source-vs-compiler preference and unsupported language constructs.

```sh
python verification/nominal_chains/compile_csharp.py --output /tmp/compile.json # mcs on PATH
python verification/nominal_chains/navigation.py --binary /abs/path/codeweave --baseline /abs/path/8407636-cli --output /tmp/navigation.json
python verification/resolution_bodies/run.py ../upstream /abs/path/codeweave /tmp/whole70.json
python verification/nominal_chains/mutate.py --root . --target /path/to/cargo-test-target --output /tmp/mutants.json
```

The optional `--mono-root` accepts a separately extracted Mono installation. The reported run used unmodified Debian trixie packages (6.12.0.199+dfsg-6) checked against package SHA-256 values in the signed Debian archive index; these dependencies are not shipped or required by Codeweave.

For checked mutation receipts use an immutable complete source tree **and a private Cargo target**: Cargo caches for concurrent variants with different kernel APIs must not be shared. A noncompiling mutant or stale dependency error is an invalid run, never a kill.
