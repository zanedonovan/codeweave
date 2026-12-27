# Continue local indexing after per-file parse errors

The pinned original full-pipeline test indexes good files even when one has a parse error. Match that ordinary full CLI behavior, preserve previous rollback with --strict, and keep library, watch, Git hook and selected-sync paths strict. Publish the good-file graph atomically and disclose incomplete results.

SpannerCG's completeness receipt can account for parse errors and still be complete; its incremental path may retain older facts for a malformed edit. Codeweave deliberately differs: omitted syntax never supplies stale facts, and a parse omission remains visibly partial. This matches the original good-file continuation contract, not its completeness label or retry/stale-graph semantics.
