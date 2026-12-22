## Why

Pinned upstream issue #841 expects developers to navigate from a forwardRef component to JSX consumers. The phase-six executable indexes `Button` but misses `Page`, and calls four unimported wrapper spellings components. Existing React Router navigation already returns a reference, so blindly adding a JSX edge could duplicate it.

## What Changes

Published graphs will distinguish source-backed JSX element references from imperative calls, authenticate scoped React/styled wrapper imports, and preserve real calls in a render callback. Native raw-oracle output will remain separately reproducible. This deliberately does not emulate upstream's global-name fallback.

## Capabilities

- Modified: `graph-semantics` (source-evidenced relationships and navigation).
- Out of scope: React runtime execution, arbitrary user HOCs, bundler aliases not present in the existing ESM resolver, token usage benchmarks, or blanket parity claims.

## Impact

A new extraction/derivation epoch is required. Previous snapshots are not modified unless republished. No external service or network is added.
