## Why
Two actual C++ resolution bodies need declared return types across directly included local headers, not guesswork on the outer method name.
## What Changes
Bind plain niladic C++ factories and visible direct public methods to exact matching local out-of-line definitions. Preserve unsupported or conflicting cases as unresolved.
## Capabilities
### Modified Capabilities
- `graph-semantics`: local declared receiver path and optional standard library type assumption.
## Impact
Local C++ index/queries only. No compiler execution or network dependency during indexing.
