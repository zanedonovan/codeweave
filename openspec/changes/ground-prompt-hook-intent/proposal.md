## Why
The opt-in local prompt hook checks common prose using loose name matches. A single coincidental token can inject irrelevant repository metadata. Conversely, actual code questions in many languages do not use English keywords.

## What changes
Separate a cheap multilingual structural-intent signal from evidence that the selected repository contains an appropriate declaration. Reuse bounded identifier segment retrieval from explore; do not make a client hook, additional MCP tool, or raw source read automatic.

## Capabilities
- Modified: agent-runtime (explicit client integration).
