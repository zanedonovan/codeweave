## Why

Source edits, unrelated writes and lost directory events currently wake the same full reindex. Persistent failure needs a bounded recovery signal, not either a busy loop or silent data loss.

## What Changes

Use held-root event classification and generation-fenced path batches. Attempt selective publication only through existing source/checkpoint validation, otherwise safely reconcile the whole configured checkout. Keep background recovery after prolonged failure; do not claim freshness or publish paths to remote clients.
