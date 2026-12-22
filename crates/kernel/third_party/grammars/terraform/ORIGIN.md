# Native Terraform dialect

https://github.com/tree-sitter-grammars/tree-sitter-hcl/tree/v1.2.0/dialects/terraform

The published WASM from npm @tree-sitter-grammars/tree-sitter-hcl 1.2.0 (WASM SHA256 0d9ef3ae926acc0411bfecba9b34df4ea659061917b96455570a45a70824e890) uses ABI 14, whereas the Git tag’s checked-in parser.c uses ABI 15. To match it, generate at dialects/terraform with tree-sitter CLI 0.25.10: `tree-sitter generate --abi 14 src/grammar.json`, retaining the generated headers and the original scanner. This is the Terraform dialect, not generic HCL. Production builds verify and unpack the included parser bytes; no generator or network is required. See LICENSE.

Uncompressed parser.c SHA-256: 6382ff71a14a444556ba1384a79c9d44bb5b7cb3e9194e9479dd1ed41d215c51
