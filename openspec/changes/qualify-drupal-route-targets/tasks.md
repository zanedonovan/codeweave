## Acceptance
- [x] Run the 30 original Drupal bodies; report fixture-context failures separately from actual source results.
- [x] Run public CLI cold/warm, nested YAML and namesake negatives, SCIP and PHP reflection controls without a web server.
- [x] Independent read-only review and scoped mutation tests.

## Verified evidence
- `verification/drupal/raw30.json`: all 30 unchanged original bodies ran (52 expectation sites); 30/30 original, 27/30 Rust. Synthetic lookup cases 402, 448, 493 lack project source and remain raw failures. No authority to convert them into resolved edges.
- `verification/drupal/public.json`: pinned Debian PHP 8.4.27 reflection/invocation with PyYAML 6.0.3 checks the exact target and rejects its private replacement. CLI cold/warm checks confirm absence of an earlier false route from multiline scalar text in .58. No external server or Drupal registration claimed.
- `cargo test -p cg-indexer --test gin_chain` (12/12) and `-p cg-extract --test template_boundaries` (18/18): separate project namespaces, compiler precedence, source metadata, valid and malformed configuration.
- Independent read-only review of `b474669`, integrated `f35c86a`. Four selected compiled mutants killed; see `verification/drupal/mutations.json`. This is not a project-wide mutation score.
