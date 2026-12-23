## Why
A client without a bound checkout currently sees a projectPath selector it cannot use. A 4096-character string may exceed the transport's actual 4096 UTF-8 byte limit. Transactions and admissions should be intelligible without discovering any additional repository.
## What Changes
Describe only operator-bound path aliases, clarify string budgets and selection guidance, and replay the input-limit, required-path and unindexed upstream groups against real transports. Preserve deliberate disagreements about protocol errors and implicit checkout access.
## Capabilities
- Modified: cli-mcp.
## Impact
Read-only stdio/HTTP discovery and validation; no database or client-profile write, access grant, new tool or implicit path access.
