# Expose opt-in local MCP graph navigation

## Why

The existing local SDK and ordinary `navigate-index` CLI can navigate a bounded static graph at an exact published revision. Local coding agents should be able to request those same operations through an explicitly granted stdio MCP tool, without granting a remote or checkout-reading capability. The old initialized stdio sessions advertised one, nine and four tools in default, all and adaptive modes respectively, and refused the unregistered navigation tool.

## What changes

- Add an explicit local stdio `serve --local-navigation` option for an existing archive and explicitly configured repository. Append one read-only tool, `spannercg_navigate_index`, independently of the ordinary tool catalog and selection policy.
- Require one exact `atRevision` and a typed `request` for the six existing SDK navigation operations. Reuse the ordinary CLI's request validation and the SDK's held read view, bounds, result projection and honest partial/truncated signals.
- Keep the existing read admission and cancellation discipline. Never use navigation input to choose another archive, repository, checkout, source or revision.

## Impact

A small local opt-in transport, not a graph algorithm, index, schema, source-reader or remote permission change. Ordinary default, all and adaptive discovery retain their existing choices; explicit opt-in adds one tool in each mode. The official SDK tests compare the new tool with direct local graph results. Separate ordinary CLI and raw JSON-RPC sessions compare the six navigation operations on a normally published graph and confirm refusal over our own HTTP/connect endpoint. Installer and daemon grants are unchanged. The 13 earlier helper-backed original graph declarations are already credited; this change adds no original raw credit, coverage, token, release or full MCP parity claim.
