## Why
The source-backed SwiftPM wrapper profile currently refuses each target containing a class, even where an ordinary final class has exact raw wrapper and metatype observations. This blocks navigation without any evidence of dynamic execution.

## What Changes
- Admit a narrow Linux-only source profile for root SwiftPM targets containing ordinary final classes as wrapper consumers or metatype targets.
- Require the existing literal manifest shape, direct complete admitted target inventory, exact held source stamps and raw source anchors; preserve the pure-struct profile.
- Bump derivation evidence so existing archives refresh atomically; do not change raw extraction or claim original-body parity.

## Impact
- Graph publication and local source navigation only. No Swift compiler, package build, runtime, remote loading, or inferred class wrapper declarations.
