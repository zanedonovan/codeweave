## Why
A decorator on a controller establishes its local path, not the module mounting prefix or a deployed URL. Source-aware navigation should expose a declared prefix when the actual module-to-controller chain is present, and not invent a path from lookalike names, mocked rows or a dynamic Swift segment.
## What Changes
- Add narrow static Nest module mount evidence; preserve stable bare route symbols/handler relationships and distinguish observation from deployment.
- Inspect explicit Vapor, SvelteKit and Astro source conventions separately from project resolution. Check Swift wrapper dependencies through the public graph without inventing target membership.
- Compare 22 unchanged framework tests and two Swift extraction tests against the reference and the port, with supplementary controlled module/compiler and incremental checks.
## Impact
Local SDK and index; no automatic execution of repository code, network service, remote writes or additional MCP permissions.
