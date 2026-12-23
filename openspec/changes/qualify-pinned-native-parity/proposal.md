## Why
A comparison with two wrappers around the same parser cannot establish language parity. The selected upstream tests explicitly skip when their own native addon is missing.

## What Changes
Verify the genuine pinned addon and its separate WASM fallback, then compare actual Codeweave source extraction to the independent reference. Preserve skipped, divergent, and malformed outcomes separately. No production N-API or WASM runtime dependency.

## Impact
Affected: graph-semantics verification for C/C++, TS/JS, Java, Python, Go and Ruby; published graph changes only for independently demonstrated source defects.
