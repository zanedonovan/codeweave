# PHP properties, declarations and literal includes

This suite uses 20 unchanged SpannerCG Vitest bodies (40 static expectation
sites) from upstream commit `0be8aa41994daa80a3f2262bed4c6ff12dc4494b`.
Eighteen create real projects. The native lane indexes each with the public
Codeweave CLI and its SQLite archive; the incoming impact assertion calls the
public CLI. The nineteenth native test executes the public spelling-classifier
SDK, `cg_indexer::is_php_include_path_ref`, through a JSON example. It does
not resolve a file by its spelling alone. The twentieth upstream predicate
passes mocked database IDs into an internal matcher and asserts a confidence
score; it runs only on the reference. Codeweave has no such probability API.

Baseline .62 passed 4 of the 18 graph cases; this change passes 16 of those
same 18 (+12, none lost), plus the new classifier. The two remaining literal
disagreements both expect a file import for bare PHP include syntax without
any PHP include-path or working-directory evidence. The interpreter checks
show why that assumption can select the wrong file.

```sh
cargo build --offline --locked -p cg-indexer --example inspect_php_ref -p spannercg --bin codeweave
cargo test --offline --locked -p cg-indexer --test scala_php_factory
python3 verification/php_members21/run.py ../upstream target/debug/codeweave target/debug/examples/inspect_php_ref /tmp/php-bodies.json
python3 verification/php_members21/compiler.py target/debug/codeweave /path/to/verified/php17 /tmp/php-controls.json
```

The optional PHP 8.4.27 runtime archive has the same layout and Debian package
SHA-256 pins as `verification/local_php_scala/check.py`. The control verifies
the binary and private library against the actual pinned package members.
Only temporary, verifier-authored PHP files run: no repository entry point,
Composer configuration or autoloader executes. Paired source bodies continue
to be identified individually by the hashes, titles, lines and expectation
counts in their receipt. The ten authored observations are not ten more
upstream sites.

The graph distinguishes an actual declared type from the restricted case of
one private, untyped field assigned from its setter's own typed parameter.
Both give **possible** virtual member navigation, not a particular dynamic
implementation or a claim that the setter ran. Property names remain
case-sensitive; class and method names use PHP's insensitive lookup. The
model abstains on ambiguous definitions, unsafe project markers, compiler-owned
endpoints, unresolved ancestry and unsupported syntax. It is not a classpath
resolver: matching declarations in the same source layout and nearest
Composer-marker scope do not prove an application loads them. Ordinary traits,
dynamic properties, union/intersection types, conditional imports and general
assignment flow remain out of scope. An explicit `__DIR__ . '/relative.php'`
can bind to an indexed file; a bare include does not prove that association.

`final.json` and `compiler-final.json` replay the same cases with the
joint .63 executable built from 8ec75944abf05fcb382c9fa89c34471a7f5f1b89.
`upgrade.py OLD_CLI NEW_CLI OUT.json` separately indexes three files with a
.62 binary, then opens that untouched archive using .63: all three raw facts
are rederived with no source changes, the previously missing exact
possible-virtual member is present and matches a fresh index, and a second sync
uses all three cached files without republishing. This is one archive-lifecycle
observation, not a new original test. Historical binary coverage is discarded
rather than merged with the candidate.
