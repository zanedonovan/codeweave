## Why

Existing admission tests cover generic blocking workers and queued MCP requests. Add deterministic application-level evidence for an already admitted real local read that completed the query but has not yet returned its response.

## What changes

Test the existing cancellation contract through the actual local request handler, using the normally indexed fixture and a channel return barrier. No production, transport, coverage-gate or denominator changes.
