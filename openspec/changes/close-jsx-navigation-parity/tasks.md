## 1. Baseline
- [x] Inspect all four original HOC cases and the original JSX Route case; run previous CLI and identify missing vs already-working behaviors.
- [x] Identify exact non-conforming original bindings and scope a source-adjudicated corrected fixture.
## 2. Implementation
- [x] Add source-bound published HOC declaration/callback ownership with aliases, keep raw oracle independent.
- [x] Preserve JSX navigation through tagged references, with no second owner/site edge for a route.
## 3. Acceptance
- [x] Run named Rust tests, paired original/previous/candidate CLI fixtures and public callers/impact positive+negative checks.
- [x] Independent read-only review of the production slice + named tests.
- [x] Five targeted live mutations killed by named semantic assertions in private copies (verification/jsx_render/mutations.json).
- [ ] Independent immutable release acceptance beyond the owner’s bounded suite.
- [x] Commit bounded CLI evidence and read-only review findings (verification/jsx_render/README.md and observed.json). No archive or full-parity assertion on source checks alone.
