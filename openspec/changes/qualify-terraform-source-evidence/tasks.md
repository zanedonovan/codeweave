## Tasks
- [x] Pair the full 25 extraction and two project-level original tests without invented helpers.
- [x] Validate original source-shaped decoys and corrected positives through native publication, with source-free warm retraction.
- [x] Independently review and preserve raw failures and unresolved uncertainty.

Independent review accepted the bounded implementation; evidence is in
`verification/terraform_declarations/`. All 27 old and new unchanged bodies
passed, six native guard tests passed, and three selected mutants were killed.
Compiler/deployment semantics and current runtime state were not verified.
