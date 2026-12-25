## Why

Cross-file navigation through a declared instance field is common in constructor-injected Java services. The current imported parameter proof does not cover it, even when the ordinary source compiles.

## What Changes

- Reuse the imported receiver provider census for one explicit final field with a verified ordinary constructor assignment and flat zero-parameter methods.
- Certify the field binding using AST receiver identity and graph containment, not raw normalized spelling alone.
- Preserve the exact source anchors, import ownership, target visibility/signature, overlay uncertainty and raw reference semantics.

## Impact

Java graph navigation, bounded source proof and focused source-only tests. No runtime injection, concrete dispatch or full Java type analysis.
