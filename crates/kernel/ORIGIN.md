Standalone port of cloudspannerecosystem/spannercg codegraph-kernel at 0be8aa41994daa80a3f2262bed4c6ff12dc4494b (MIT). Grammar artifacts in third_party retain their own licenses. Kotlin license restored from https://raw.githubusercontent.com/fwcd/tree-sitter-kotlin/0.3.8/LICENSE (source version recorded in build.rs).
The 20 native syntax walkers are upstream Rust. The Rust-only entry point, bounds, decoding, and adapter replace its Node N-API boundary. Parser dependency versions are fixed at the original lockfile revisions. There are no Google, Node, or WASM runtime requirements. Recursive syntax walking is preceded by a bounded iterative preflight; the upstream benchmark-only global environment switches do not alter results here.

The six vendored generated parser.c files are shipped as .gz.b64 text chunks.
Cargo reconstructs them locally in OUT_DIR, verifies the original bytes against
the pinned raw length and SHA-256 (packaging/GRAMMARS.tsv), then compiles them
with their unmodified plaintext scanners and headers. No Python, Node or network
is used for this step. For inspection, use the optional Python utility:
`python3 packaging/grammar_pack.py unpack --raw-dir /tmp/spannercg-parsers`.
`verify --raw-dir PATH` additionally checks byte identity with the original
source directory. Unpack rejects overwriting an existing parser.c.

Nix and Terraform/OpenTofu use new Rust ports of the pinned JavaScript source visitors. See each third_party/grammars/ORIGIN.md in its language directory for grammar source, license and generation details. These two frontend additions do not alter the original 20 kernel walkers.
