## Why
The unchanged Objective-C resolution bodies at lines 4397, 4426 and 4486 navigate an outer selector through a declared factory return. Each fixture factory explicitly returns nil. Navigation to the statically selected method does not prove that the implementation executes.
## What Changes
Support bounded nested zero-argument message syntax, static result-class/instancetype and a unique declared superclass member in one source context. Mark static-only edges explicitly; never infer execution of a nil receiver.
## Capabilities
### Modified Capabilities
- `graph-semantics`: distinguish static Objective-C selector navigation and runtime invocation.
## Impact
Local Objective-C indexer, focused tests and strict paired original comparisons. No SDK or runtime execution.
