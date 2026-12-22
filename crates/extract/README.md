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

## Additional native infrastructure/configuration support

Two standalone Rust visitors port the original JS/WASM extractors: Nix
(`.nix`) and Terraform/OpenTofu (`.tf`, `.tofu`, `.tfvars`). This brought the first release to **22
language IDs**, before the additional seven native visitors listed below. The first 20 use the original Rust engine. Nix tracks curried
bindings, inheritance, static import/callPackage and module-list paths.
Terraform emits qualified resources, data, provider aliases, locals, inputs,
outputs, module references, and tfvars assignments. Dynamic paths and provider
expressions are not evaluated. Registry modules, options evaluated by the Nix
module system, and cross-directory Terraform input/output resolution need a
separate resolver; syntax facts alone do not prove those relationships.

`tests/iac-oracle` was produced by the same pinned upstream on ten new source
files. All 193 nodes, 183 syntax containment edges, and 263 unresolved
references (including scope, UTF-16 locations and signatures) are compared;
this is source-local extraction, not full-project graph parity. The inputs
include three real Nix files from nix-community/tree-sitter-nix at 3d0173d
(MIT, retained at ../kernel/third_party/grammars/nix/LICENSE), five verbatim
Terraform examples from the pinned SpannerCG/terraform package, and two
purpose-built controls. Fixtures are parsed, **never evaluated or deployed**.

Rebuild both independent upstream oracles from the workspace:
```sh
node crates/extract/tools/record-upstream.cjs /path/to/built/original crates/extract/tests/iac-oracle crates/extract/tests/iac-fixtures
node crates/extract/tools/record-iac-tables.cjs /path/to/built/original crates/extract/tests/iac-tables.json
cargo test --locked --offline -p cg-extract -p cg-kernel
```
The second check compares every native grammar symbol and field name by ID,
grammar ABI and parse-state count directly with the pinned WASM grammars.

### Delphi form resources

`.dfm` and `.fmx` use a native textual `object`/`inherited`/`inline` parser, not a Pascal grammar or an IDE. Component identity includes the original file and line, nested components produce containment and `On*` assignments reference a handler. Multi-line properties are skipped, and columns count UTF-16 units. `tree-sitter` on a containment edge is the existing legacy default syntax-producer label, **not** an assertion that Tree-Sitter parsed the form. Binary DFM and Pascal source are different formats; this form parser does not claim either.

### Additional native source visitors

All seven formerly JS-only standalone families below use separately pinned
**native** tree-sitter grammars and handwritten Rust visitors. There is no JS
interpreter, WASM host, Google account, Spanner, or network call at runtime.
Delphi form resources are the text-format exception described above.

| Language / fixture count | What was exercised against the original |
|---|---|
| ArkTS / 2 | ArkUI struct/decorators, components, chained attributes, TypeScript functions |
| Erlang/OTP / 6 | Module and package files, header macros, exports/specs, multi-clause functions and static dispatch |
| Solidity / 4 | Contracts, interfaces, modifiers, imports, inheritance, events, errors, methods, constructors and fallback/receive |
| Objective-C / 7 | Interfaces/implementations, protocols, properties, selector and C calls, factory chains, typedefs |
| Pascal/Delphi / 25 | Units/programs/DFM/FMX, types, declarations vs implementations, callback and parenthesis-free calls |
| COBOL / 7 | Fixed/free source, data/procedure copybook fragments, group spans, scoped writes, paragraph calls, CICS and DB2 includes |
| VB.NET / 5 | Namespace, modules and members, static/instance calls, imports, XML literals, LINQ, nullable and abstract constructs |

The 56 checked-in source snapshots independently compare **363 nodes, 307
syntax edges and 181 unresolved references**, including IDs, signatures, flags,
hierarchies and coordinates. They include original integration-test inputs and
named synthetic controls. They do **not** establish semantic equivalence for
arbitrary production code, inter-file link accuracy, framework coverage or
uniform performance. Objective-C++ uses the original Objective-C grammar and
does not promise complete C++ understanding. COBOL's original free-format
transform adds seven columns to nonempty lines; its reference column is the
transformed line's UTF-16 column. VB.NET inherits the original parser's
call-vs-array ambiguity. Absent static targets are not proof a call never occurs.

For the additional sources use `record-upstream.cjs` as above, substituting
`standalone-oracle` and `standalone-fixtures`. For the matching table oracle
use `record-iac-tables.cjs <original> <out.json> arkts erlang objc solidity
pascal cobol vbnet cfml cfscript cfquery`. Matching ABI/parse-state counts
and each symbol/field name by numeric ID are reproducible diagnostics, not
proof that two unknown grammar revisions are byte-identical.

Of these, 43 files are the actual string fixtures from SpannerCG's MIT-licensed
`__tests__/extraction.test.ts`; the original line range and SHA-256 for each
are recorded in `tests/standalone-origin.json`. To verify them, run
`node crates/extract/tools/fixture-provenance.cjs <original> crates/extract/tests/standalone-fixtures <output.json>`.
Two Erlang syntax samples (attributes.erl, expressions.erl) retain their
Facebook notices and the grammar's Apache-2.0 license at
`../kernel/third_party/grammars/erlang/LICENSE`. The remaining eleven are
purpose-built controls, not vendor workload evidence.

**Verification beyond happy-path snapshots.** Invalid native ABI, UTF-8/arena
boundaries, malformed JSON, unknown enums, bad row counts and row indices
produce explicit errors. Ambiguous text-only endpoints are not silently
resolved; test corruptions exercise both endpoints and references.
`tools/visitor_mutations.py <repository> <output.json>` clones into a fresh
temporary directory, runs a clean positive control and independently injects
one semantic defect per language. At revision 0e2974f all seven mutants
compiled and failed their expected real oracle (see
`tests/visitor-mutation-result.json`). This is **seven targeted mutants**,
not a general mutation score or a coverage percentage.

The pre-parser has 17 byte-level comparison inputs, separate from the graph
counts above: Rust matches 16 pinned outputs. On the explicit C++ contrast
case Rust does not alter macro-looking content inside comments and string
literals; the upstream regex does. We test both sides of that difference.
Short `__cplusplus` regions are blanked only when preprocessing C;
nested directives or large regions are deliberately left in place. The
initializer macro rewrites only the original end-of-line `=` or `= {` shape.

**Recovered TypeScript is explicit, not a second runtime.** The pinned
`src/db/spanner-push.ts` contains a valid `as import("…").Type[]` assertion
that both the grammar and its WASM version read as an empty subscript. If
*every* CST defect is a zero-width missing index attached to this exact
string-import assertion, native TS/TSX extraction emits best-effort facts
and source-free line/UTF-16-column `parse_recovery` diagnostics. Unrelated
syntax errors and excessive defects still fail closed. 32 nodes / 34 edges /
299 references of that real upstream file, plus a small independent fixture,
are compared with the original's actual recovered graph. Indexing the fixture
does not execute or connect to its database client. Other languages or syntax
patterns do not automatically get the same recovery.

The measured visitor-branch follow-up adds eight targeted inputs, including
dynamic OTP calls, object-return/property signatures, Fluent
UI constructs in ArkTS, untyped vs class receiver chains, and copybook data
layout. These yield an additional 43/35/66 nodes/edges/references. Some
defensive `None` arms in the visitors guard mandatory fields of a valid
pinned grammar and may not be reachable through valid production syntax;
their presence is not counted as coverage.

C-preprocessing caveat inherited from upstream: the `__cplusplus` guard
opener is a prefix test, not a compiler. A mixed condition such as
`defined(__cplusplus) || FEATURE` can hide declarations even when FEATURE
would be active. A compiler-backed index is needed to interpret real build
flags; keep this limitation separate from the byte-level comparison above.
