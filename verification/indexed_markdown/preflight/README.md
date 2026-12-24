# Explicit Markdown pre-epoch observations

These are actual results from the shared Phase 27 preflight executable (SHA-256 recorded separately by both executable-based receipts), not the yet-to-be-frozen integrated epoch. The production renderer source was committed at `bfb04f1e13e40a6def2442985e747ff1d80bf78e` before these probes. The mutation runner binds the exact module to Cargo-selected Rust dependencies and compiles each selected fault independently; all three faults compile and are killed by a named test, after the 7-test baseline.

The 19 previously paired, unchanged upstream declarations executed in five lanes:

| Lane | Passed | Actual assertion calls |
|---|---:|---:|
| Reference | 19/19 | 47 |
| Default JSON, no retention | 5/19 | 25 |
| Default JSON, retention | 6/19 | 25 |
| Explicit Markdown, no retention | 10/19 | 36 |
| Explicit Markdown, retention | 17/19 | 46 |

Default JSON results remain separate from this optional representation; no new raw default parity or denominator credit. The retained Markdown file-view disagreements are the no-fence requirement (literal fencing is deliberate) and the exact one-line dependency header (the actual dependency relation is independently checked). Actual CLI and official stdio/HTTP/bridge results, scope refusal and worktree notice are in `controls.json`. Decoded UTF-8 bytes are not model input-token savings. Final integrated executable replay and independent qualification are still required.
