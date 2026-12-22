- [x] Verify and implement Cargo target and inherent navigation evidence, including retraction and false-link controls.
- [x] Compile offline and exercise the real CLI against public source and positive/negative fixtures; run the four unchanged Rust cross-module reverse-file predicates separately.
- [x] Obtain independent source review, strict spec validation, and freeze source and evidence.

Local evidence: 14/14 acceptance tests; the public example, two exact call sites, absence of the unrelated destructor and nine compiler-backed controls in [compiler-owner.json](../../../verification/rust_examples/compiler-owner.json); four unchanged reverse-dependency bodies in [reverse-owner.json](../../../verification/rust_examples/reverse-owner.json). Scoped source read-only reviewed; no full language-equivalence claim.
