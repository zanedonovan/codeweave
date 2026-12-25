## Approach

Use the existing checked checkout descriptor, source observation and exact indexed-file digest verification. A separate local-only grant holds the checkout descriptor, verifies its repository binding in the same cancellable SQLite read view as the graph response, then observes only up to four distinct returned primary repository file identities (four MiB each). The result carries an explicitly sampled, not persistent, diagnosis. Paths beyond the cap, cross-repository metadata and nested relationships are not inspected. A protected or unsafe file remains uninspected, without exposing error detail or new bytes. The grant refuses an unbound archive view; never interpret projectPath as authority to inspect a checkout.

## Alternatives and limits

A watcher or mtime proxy cannot establish the actual byte digest. Sampling at result emission detects same-size/same-mtime edits; the result can still become stale immediately. Whole-current-file fallback would violate retention and coordinate semantics, so is intentionally unsupported. No default discovery or per-request tool parameter is changed.
