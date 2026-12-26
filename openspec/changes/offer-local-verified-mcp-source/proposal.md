## Why

Local MCP node/Explore return archived source only. The existing explicit CLI verified-checkout profiles can inspect digest-matched source without retention, but agents cannot use that source through public MCP. Preserve all ordinary archive and freshness-only behavior.

## What changes

- Add a separate explicit Unix local-stdio checkout-source profile for node and Explore.
- Bound source to selected primary result bodies, same published read view and fixed checkout identity; never accept an arbitrary caller checkout.
- Preserve typed JSON and explicitly authorized Markdown presentation, source retention, existing graph evidence, tool grants and remote transports.
