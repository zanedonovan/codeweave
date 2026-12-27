## Why

A caller selecting a specific indexed file can currently receive definitions from another file ending in the selected path. In particular, a symbol or line missing from an exact held path may silently resolve to a nested suffix, misdirecting an agent's next read or graph traversal.

## What changes

Apply a shared exact indexed-file selection fence across ordinary Node, callers, callees, impact and qualified-definition fallback. If the selected repository's held file inventory includes the exact normalized path, constrain definition lookup to it, including on a symbol or line miss. If no exact indexed file exists, preserve the current bounded suffix lookup and ambiguity behavior.

## Impact

Query-only correctness change. No index derivation, database schema, API schema, source grant, unscoped ranking, or unchanged-original raw parity qualification change.
