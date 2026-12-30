## Why
A named re-export has a raw import reference but no dependency when its barrel is never consumed. A matching local name may instead receive that edge. The held main203 and pinned SpannerCG agree on existing downstream calls, but differ on independent no-consumer dependencies.

## What changes
Resolve an exact ordinary JS/TS module named remote export occurrence through the existing export chase, preserving explicit source authority and import-only semantics. Do not copy upstream global name matching, expand wildcard or source-default extraction, or change ordinary consumer bindings.

## Capabilities
### Modified Capabilities
- graph-semantics: publish explicitly supported static re-export dependencies without treating the relationship as invocation.
