# Qualify local Express route declarations

## Why

Explicit web-route inspection currently misses a long literal Express route with an inline handler. The original bounded-framework-ID test at line 45 passed on its reference implementation but the historical native comparison returned zero route nodes. Its route-node and identifier predicates concern extraction, not package installation or server execution. Ordinary indexing also needs a source-qualified route declaration rather than a match on the name `app` or `router`.

## What changes

- Retain the full bounded literal label and a compact stable site ID for explicitly inspected Express declarations, including inline handlers without invented handler references.
- Qualify ordinary root JavaScript/TypeScript route declarations only with an admitted root Express dependency and a direct, unambiguous factory binding. Preserve source evidence and the existing publication path bound; retract on loss of authority.
- Keep inspection and publication bounded, preserve the existing React/Nest contracts, reference ownership and source-admission rules. Do not execute or install Express.

## Impact

This is a narrow static source-navigation slice, not Express runtime registration, package resolution or monorepo support. Require real old/new ordinary CLI evidence, targeted native tests and one compiling selected-fault rejection/restoration. Only a separate actual unmodified original test through its authenticated adapter can change the raw comparison score. A translated predicate, local test or public CLI demonstration is not original raw credit or full coverage.
