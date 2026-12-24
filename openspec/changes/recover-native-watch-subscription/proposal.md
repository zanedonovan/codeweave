## Why

The existing native watcher converts every backend error into a full-rescan observation. A successful publication resets the queue's indexing-failure state even if the native subscription lost coverage. A successful graph update therefore cannot establish that the next filesystem change will be observed. This is separate from the owner daemon generation and the existing bounded publication retry policy.

## What changes

Track the current native subscription's bounded local generation and health independently from graph-publication outcomes. On an observed backend error, invalidate the old observation generation, schedule a full scan, retire only that subscription, and attempt re-registration of the same held checkout with bounded backoff. While notification coverage is uncertain, keep periodic full reconciliation. A replacement subscription is not verified as recovered until a successful full scan fenced after that registration. Distinguish a rescan-indicating event from a reported backend fault. Never remove an existing graph or source-retention policy on failure.

## Impact

`cli-mcp`: native local watch/daemon recovery and bounded metadata in the already authorized watched-repo observation receipt. No new MCP tool, path, daemon stop permission, input argument, graph schema, cloud service or default remote transport behavior.

`quality-parity`: four unchanged upstream watcher resource-exhaustion bodies are reference-only because they inject JavaScript fs.watch internals. Actual native resource/rearm/publication controls are independent. Retain the old raw disabling-policy differences.

Scope is Linux/macOS, one existing watch owner and its checked checkout. No shared OS quota/signal manipulation, background discovery, arbitrary paths or additional source reads. No claimed exhaustive backend error detection or checkout freshness.
