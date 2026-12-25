## Why

Common Java services have multiple declared instance fields initialized by one constructor. The single-field proof withholds all calls in a mixed-field method even when exact declared type and target ownership can be established.

## What Changes

- Generalize the existing Java field profile to a bounded one-to-one constructor field assignment map.
- Select each direct receiver independently while reusing imported and explicitly qualified type authority and the same provider/member census.
- Preserve the single-field and parameter proofs, original raw graph and runtime uncertainty.

## Impact

Java source navigation for ordinary constructor-assigned fields, focused source-only controls and graph derivation. No DI, framework injection or runtime dispatch inference.
