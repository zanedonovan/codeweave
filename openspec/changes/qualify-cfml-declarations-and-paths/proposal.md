## Why
A CFScript function nested inside a tag method is not another component method. A component name at the end of an arbitrary path does not identify a local superclass or typed receiver.
## What Changes
Pair actual CFML extraction, inheritance and receiver-resolution tests with Rust. Preserve declaration ownership, source offsets and only source-grounded component navigation.
## Capabilities
### Modified Capabilities
- graph-semantics: distinguish CFML lexical declarations and explicit component paths from framework mappings or runtime injection.
