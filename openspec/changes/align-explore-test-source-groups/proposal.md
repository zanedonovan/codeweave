# Align Explore test-source groups

## Why
The pinned original excludes low-value test file groups from non-test context when at least two implementation file groups remain. Main199 returns a test source group between two implementation groups on the same checkout-flow corpus, consuming a file/source slot despite already exposing test callers.

## What Changes
- Preserve ordinary Explore's explicit test/file/symbol intent and one-file fallback.
- Apply the guarded test-source selection rule before file and source budgets, retaining blast-radius test evidence.
- Strengthen paired probes with ordered, file-owned source evidence.
