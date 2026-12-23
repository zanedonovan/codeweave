## Tasks
- [x] Verify earlier whole vs weaker links, pair 33 complete pinned bodies, count 103 static assertion sites and report raw errors separately.
- [x] Validate compatible direct imports, rejected nested syntax, local shadowing and source-shaped path configuration against the real Rust API and graph.
- [x] Verify retraction, cold/warm/fresh equivalence, source anchors, selected mutants and independent read-only review.

Verified with `verification/native_script_imports/` and the existing extraction test binary. The unbound original project row stays red; selected mutation checks are not a full mutation score. No language runtime was invoked.
