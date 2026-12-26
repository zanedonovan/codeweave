## Why

Strict branch coverage remains incomplete for source-scoped Kotlin source-set relationships. Existing direct expect/actual tests focus on a single JVM implementation and an ordinary String call. Agent navigation must distinguish multiple declared platform alternatives from actual execution, and correctly bound primitive literal calls through explicit imports.

## What changes

Add a focused test-only fixture to the existing Kotlin integration suite. Verify independent JVM and Android source-set references, literal Int/Boolean common-import alias calls, conservative refusal of unsupported argument forms and a shadowed alias, and a valid explicit-visibility syntax change that retracts only one unrecognized source certificate. Check actual raw occurrences, published graph, public navigation and warm/fresh restoration.

## Impact

Tests and documentation only. No indexing, runtime, native producer, compiler authority, coverage grouping or raw parity change.
