## Why
A Java caller with an explicit imported receiver type cannot navigate to the method in the imported package. A second same-named implementation in another directory is not interchangeable.
## What Changes
Index a bounded ordinary Java field call as evidence for its source-declared receiver method, not proof of classpath configuration, initialized fields, or runtime dispatch.
## Capabilities
- Modified: graph-semantics
## Impact
Local Java source graph, revision evidence and source/CLI verification.
