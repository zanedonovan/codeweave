## Context

Compare original config-secret-redaction (7), mcp-stale-slice (6) and source-provider (9) with the pinned original. The reference may render current disk bytes via projectPath, or memoize a JavaScript provider; our MCP is checkout-free. Do not equate absence/redaction with live freshness.

## Decisions

Gate display by indexed language OR path extension before fetching any text: keys-only for YAML and Java properties, including path aliases/custom extensions. Use distinct withheld/not-retained states. The explicit local -p profile checks this policy before reading or hashing file contents. File/symbol/explore still return actual indexed structural names, paths and locations. Use actual key grammar or abstain rather than misclassifying lines of multi-line values. Do not display parser diagnostics containing source text.

## Boundaries and tests

Opt-in retained raw bytes and separately invoked raw literal search remain sensitive and intentionally available to authorized readers; not exposed as MCP node/explore output. No automatic purge of old databases; proactively identify whether reindexing is needed for old heuristic names. Verify unchanged original assertions separately from additional nonvacuous endpoint and benign-marker tests. Check retained, unretained, changed and removed checkout files, including shifted symbols. Do not emulate a live file reader, memoization or formatting in test transport just to pass.

## Existing databases

A read-only pre-upgrade graph can contain old pseudo-keys parsed from values. Graph navigation (including scored CLI queries) refuses the entire physical trust domain before looking up symbols if it contains any unverified protected constant. This guard also applies before a writer adds its optional partial index. Status, repository/file listing and explicit raw code search are separate. Re-index each affected repository to rebuild key evidence; no new authority to read a checkout remotely. The small availability cost across sibling repositories is intentional because graph walks may cross repositories. This is not a purge of raw retained content or filesystem-level backups.

Raw YAML and properties *source lines* are withheld even for specialized variants. Route declarations (e.g. Drupal routing URLs) are intentional code identities in a separate extractor and are not alleged to be scrubbed of arbitrary business strings. Ordinary source, names, filenames and deliberate raw search are not secret detectors.
