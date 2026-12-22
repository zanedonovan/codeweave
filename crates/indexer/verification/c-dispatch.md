# C callback dispatch: measured behavior

The source-local extraction sweep supplies candidate typedefs and dispatch sites. Real declarations and expression shapes in the C syntax tree confirm the matches; a string or comment resembling a type definition is not a declaration. Every edge below is a heuristic **possible call**, not evidence that the program actually invoked that function.

| Paired CLI test at upstream revision `0be8aa4` | Before | Phase 4 (reviewed C source `829e995`) |
| --- | ---: | ---: |
| Real, statically recoverable upstream C test projects successfully indexed | 12 / 14 | 14 / 14 |
| C calls with the same full source and target identity and edge kind | 4 / 23 | 23 / 23 |
| Additional C pairs on indexed projects | 0 | 0 |
| Unchanged Erlang positive/negative controls | 3 projects; 5 / 5 pairs | 3 projects; 5 / 5 pairs |

[Earlier run](erlang-c-dispatch.json) and [phase-4 per-project paired artifact](c-dispatch-phase4.json) record original test names, input hashes, independently built executable digest, and misses/extras. Both commands built their own SQLite indexes in separate directories. Site metadata and discarded runtime progress fixtures are not compared. The 31 raw C extraction-sweep fixtures are independent tests of the *preceding* stage, not 31 extra linked graphs.

**What an edge means:**

* A bare array's element type must be a demonstrated function-pointer typedef, or a pointer to a function-type typedef. Decimal literal indexes use their recorded slot, including designated initializers. For a supported dynamic subscript the result is the union of possible registered handlers. Direct writes or address escapes disqualify that table; no substitution across translation units.
* A typed receiver can select one callback field; straight-line reassignment to a known object can transfer another typed field's known handlers. Separate receiver variables do not share that reassignment. For macro-built tables, a named array lookup stays with that array. A dispatch through an arbitrary parameter of struct type, however, can include registrations of that type from tables the program would not pass in reality.
* Macro resolution performs bounded argument projection for literal initializer rows. It accepts actual local macros and directly included declarations. It does not execute a macro, invoke `cpp`, evaluate code, search system include directories, or infer unknown mappings. Nested includes, compound substitutions, multi-step aliases, token pasting, unknown flags and unproven receivers can result in no edge.
* An empty calling-convention macro in a function-pointer typedef requires a file-local unconditional definition and a fully valid control parse. The limited dual-format conditional header requires **both** table and enum projections to parse, each with its applicable macro; table evidence is visible only to an includer with an explicit switch. In both cases the file graph is marked as a partial recovery; this is not support for a general C preprocessor.
* On Unix, a quoted `.def` initializer fragment must also pass the ordinary census, including ignore, excluded-directory, size, regular-file and symlink rules. `O_NOFOLLOW | O_NONBLOCK` and the opened file's device/inode/size are checked. Tracked reads are capped at 512 KiB per fragment, 512 candidates and 8 MiB per pass. The fragment does not become an indexed file; its path and content digest affect the revision even when every actual source is a raw-cache hit. On non-Unix, auxiliary fragments are skipped rather than using unverified handle identities.

Reproduce with:

```sh
cargo test --locked --offline -p cg-indexer --test erlang_c_links
cargo build --locked --offline --bin codeweave
python3 crates/indexer/verification/erlang_c_probe.py --binary target/debug/codeweave --upstream /path/to/built-pinned-original --output /tmp/erlang-c.json
python3 crates/indexer/verification/c_dispatch_mutations.py --root . --target target --output /tmp/c-mutations.json
```

The [selected mutation results](c-dispatch-mutations.json) are not whole-program mutation coverage.
