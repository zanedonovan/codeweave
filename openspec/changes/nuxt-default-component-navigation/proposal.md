## Why

A directory-prefixed Nuxt component tag can differ from its provider's filename. The existing generic explicit-import resolver cannot determine this path-only default convention.

## What Changes

- Publish a bounded static path hint from an actual Vue template tag to its unique admitted component in a root-declared Nuxt 3 project with provable default configuration.
- Abstain when project ownership, source syntax, component inventory, explicit bindings or SCIP authority do not support the hint.
- Include derived evidence in revision convergence without changing raw extraction or pretending that an application ran.
