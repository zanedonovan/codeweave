# C-family include navigation

The source is the complete **C/C++ Import Resolution** group in
`__tests__/resolution.test.ts` at SpannerCG commit
`0be8aa41994daa80a3f2262bed4c6ff12dc4494b`. Both Vitest lanes execute the
same thirteen bodies (25 static expectation sites). Eight bodies exercise a
resolver against an explicit file inventory and supplied include directories.
One exercises source import mapping; three inspect actual temporary project
directories; one builds a project and queries its published graph. They are
not thirteen compiler or end-to-end project tests. The adapter passes the
inventory to the native Rust SDK and does not fabricate edges or derive import
mapping fields itself.

```sh
cargo build --offline --locked -p cg-indexer --example inspect_cpp_includes -p spannercg --bin codeweave
python3 verification/cpp_include_search/run.py ../upstream target/debug/codeweave target/debug/examples/inspect_cpp_includes /tmp/cpp-original.json
python3 verification/cpp_include_search/compiler.py target/debug/codeweave /tmp/cpp-compiler.json --upstream ../upstream
cargo test --locked -p cg-indexer --lib --test cpp_links
```

The compiler checks use GCC dependency generation and libclang's inclusion
callbacks with verifier-authored arguments. No arguments or commands are
executed from a repository compilation database. The test compares selected
headers with the actual SQLite file edges and CLI incoming queries, then checks
warm sync against a fresh database. It covers distinct same-named headers per
translation unit, quote versus angle precedence, an ignored earlier header,
config-only retargeting, collisions, nonexecuted shell syntax, removal,
restoration, and the original source files of case 3171 without and with a
known include root. The unsupported-command/duplicate-entry cases are native
abstention tests, not compiler observations.

The native resolver considers unconditional literal includes with ordinary
portable component names. Quoted includes first consult the including file's
directory, then the translation unit's `-iquote` and `-I` directories; angle
includes use only `-I`. Only indexed, non-SCIP endpoints can acquire a
heuristic edge. A nearer unreadable, excluded, nonregular or ambiguous candidate
blocks the lookup; a header elsewhere is not substituted. The absence of a
compilation database does not justify guessing an `include/` directory.
The read-only SDK can also operate on an explicitly complete logical inventory.
The union of declared directories is exposed for inspection only.

Only a bounded root-level `compile_commands.json` is read. Configuration bytes
and source/header paths are treated as data, not shell input. The resolver
withholds unsupported flag shapes, opaque search roots, active macro includes,
conditional directives and duplicate entries. No transitive include flags,
compiler default paths, installed SDK, header maps, CMake execution or full
preprocessor equivalence are claimed. Evidence was run on Linux, not Windows.

**Comparison policy:** guessing an extension for an extensionless spelling
(2961), guessing directory unions from file layout (3115 and 3145), and
asserting an unflagged include directory (3171) are not source-proven.
The corrected 3171 project is a separate compiler control, not a pass of the
unchanged original. A directive ending exactly at EOF (3052) is accepted only
when the original parser certificate confirms that appending a single newline
makes the entire tree clean; its coordinates and spelling are taken from the
original bytes.

Owner receipts: [13 complete bodies](owner.json), original 13/13 and native
9/13, and [9 additional checkout variants](compiler-owner.json) on GCC 14.2
and libclang 19.1.7. The compiler-controlled variants are authored checks, not
additional untouched upstream cases. Executable fingerprints identify the
actual owner run; subsequent independent release builds have their own digests.
