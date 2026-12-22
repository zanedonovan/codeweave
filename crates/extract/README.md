# Native extraction

`cg_extract::extract(path, source, language)` emits a storage-neutral GraphFile.
All 20 upstream native kernel identifiers are available: TypeScript, TSX, JS,
JSX, Python, Go, Rust, Java, C, C++, C#, PHP, Ruby, Swift, Kotlin, Scala, Dart,
R, Lua and Luau. CUDA/Metal extensions use the C++ grammar with
layout-preserving qualifier/attribute handling; they are not extra grammars.
The 4 MiB input budget and syntax-tree depth/size bounds fail per file with a
diagnostic. There is no shell, user build hook, external service, embedding
model or network dependency during extraction.

## What was migrated

The original *already* had MIT-licensed native Rust walkers. We retained the
real walkers/grammars, removed Node/N-API, ported the binary record decoding
to Rust, and ported common macro/dialect normalization for C#/C/C++.
The adapter preserves source IDs, 1-based lines, 0-based UTF-16 columns,
signatures, docstrings, metadata, edges and unresolved references. It never
resolves ambiguous symbols on its own.

For the production graph, a symbol reported twice for the same source span
collapses to one definition with the scoped qualified name and alternate names
in metadata. Real declarations on different spans that receive the same
upstream ID remain distinct; row-based endpoints follow their real row, while
ambiguous text-only endpoints are skipped with a diagnostic. The separate
`extract_raw` API returns original walker facts and is not suitable for direct
database insertion.

## Evidence and bounds

`cargo test -p cg-extract` compares 41 committed inputs with snapshots *from
the pinned upstream WASM implementation*, across all 20 language IDs. It
compares full normalized nodes, edges and unresolved references (omitting
only wall time, default/implicit fields and file-context redundancy). It
separately tests duplicate aliases, same-line declarations, malformed/deep
input, Unicode and CRLF. To regenerate with the original project and its
development dependencies available, run
`node crates/extract/tools/record-upstream.cjs /path/to/built/original crates/extract/tests/upstream-oracle`.
Node is a reference test generator only and never needed for the Rust build,
offline tests or production.

This is not feature parity for every upstream grammar and repository.
Malformed trees do not fall back to upstream's JS/WASM recovery. Obscure
macro-heavy C/C++ may still differ from the full JS preprocessor; the port
does not run a real C compiler/preprocessor. Dynamic runtime dispatch,
framework-specific synthetic edges, WASM-only grammars and other language
frontends are not inferred by these syntax walkers. Treat extraction,
heuristic resolution and compiler-backed SCIP links as separate layers.
