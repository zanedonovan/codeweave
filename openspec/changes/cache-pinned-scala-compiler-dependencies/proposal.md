## Why

The whole-body qualification run failed before producer provenance because the official Maven Central Scala dependency download returned HTTP 429. Repeated QA sibling runs should reuse only the exact immutable compiler dependencies, without reusing any verification outcome.

## What changes

- Add a trusted main-branch dependency-only cache seed workflow and an exact-key restore-only consumer in the whole-body job.
- Verify the fixed eleven-JAR manifest and complete regular-file inventory before saving or staging a fresh compiler directory; fail closed on invalid input.
- Keep bounded official Maven downloads on a clean miss. Do not cache test results, producer binaries, provenance or decisions.

## Impact

Build and verification reliability only. No product behavior, compiler/source oracle, original census, raw assertion, coverage or release gate changes.
