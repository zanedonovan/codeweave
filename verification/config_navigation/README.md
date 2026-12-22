# Configuration and stale-source navigation

[Original 22 assertions](original-observed.json) · [41 actual CLI/MCP and real previous-database checks](public-observed.json). Digests identify the Linux working candidate, not a released package. These counts describe separate observations and must not be added as a product parity score.

| Pinned original suite | Original passed | Native, unchanged bodies |
|---|---:|---|
| config-secret-redaction | 7/7 | 7/7 via actual graph rows and fresh native MCP sessions |
| mcp-stale-slice | 6/6 | 0/6: the original opens projectPath and/or describes current disk drift; the server does neither |
| source-provider | 9/9 | Not run on Rust: these operate on a JS-specific provider/callback and cache interface |

The nonvacuous public checks require actual qualified keys in a file, bare/symbol, scoped, search and explore result; while retention is on, explicit raw search must demonstrate that the harmless withheld marker is actually present. Then test checkout edits/deletion, correct retained range, re-sync and explicit digest-verified local reads. Remote graph reads operate on a published snapshot; they cannot tell whether somebody edited a working tree. Protected source is withheld, not reported as missing. Ordinary source, file names and deliberately modelled route strings are not a general secret scanner.

A pre-upgrade graph can contain a config value misclassified as a symbol. Until all such repositories in that physical database are reindexed, cross-repository navigation, including ordinary scoped navigation, fails explicitly. This applies to read-only databases that have never been reopened for writing. The migration probe actually indexes with the previous e340f45 binary, verifies a value-derived identity, checks refusals on the new binary, then reindexes and verifies both deletion of the identity and presence of genuine keys. Access to the raw database and deliberately retained text-search API is **not** redacted; protect it like the source repository. Disable retention with a full sync to revoke raw text search (not a claim about storage media/backups).

The extractor [uses the MIT-licensed YAML syntax tree](https://docs.rs/tree-sitter-yaml/0.7.2/tree_sitter_yaml/), selecting only unambiguous scalar mapping keys, and respects [Java logical-line/key separators](https://docs.oracle.com/en/java/javase/21/docs/api/java.base/java/util/Properties.html#load(java.io.Reader)). Complex keys and unsupported escapes abstain. A malformed YAML document does not supply partial keys; independently valid earlier documents can survive. One existing native sample previously accepted a key from its malformed second document: the test now explicitly expects only the valid first one. No upstream assertions were changed.

```sh
python3 -B verification/config_navigation/original.py ../upstream PATH_TO_CODEWEAVE /tmp/original.json
python3 -B verification/config_navigation/public.py PATH_TO_CODEWEAVE PATH_TO_e340f45_CODEWEAVE /tmp/public.json
cargo test --locked -p cg-extract --test template_boundaries
```
