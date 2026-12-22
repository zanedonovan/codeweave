## Why
Two unchanged integration tests show missing incoming calls: a named class's static implementation and a typed parameter's callable object member. Looking up the member name alone would link an unrelated class.
## What Changes
Resolve bounded named relative TS imports to uniquely declared, signature-compatible public members, distinguishing static implementations from structural declarations.
## Capabilities
- Modified: graph-semantics
## Impact
Local TypeScript graph and snapshot version only. No compiler invocation in production.
