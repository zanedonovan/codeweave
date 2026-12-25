## Why

Compiler-valid Java parameter and final instance field controls can use an explicit fully-qualified type without an import. The existing imported receiver proof intentionally withheld those links.

## What Changes

- Reuse the shared Java receiver/provider proof with a separate qualified-type authority from exact source syntax and raw type segments.
- Reject package prefixes that can instead denote visible or competing types.
- Preserve the existing imported profile, raw graph facts, target signature and compiler authority checks.

## Impact

Bounded Java declaration navigation, field and parameter tests, and source graph derivation. No full classpath/type checking or runtime dispatch.
