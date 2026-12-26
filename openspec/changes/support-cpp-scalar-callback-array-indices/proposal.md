## Why

The pinned C++ grammar uses a subscript argument list while the ordinary C grammar uses a scalar index field. The same-translation-unit callback array bridge currently reads only the C field. Actual strict C17/C++17 source-only controls show C four existing relationships and C++ none despite equivalent raw call sites. One separately unsupported cast/address binding remains outside this change.

## What changes

Read the exact single scalar C++ subscript-list child, using the existing C selector and table authority. Keep C, raw extraction, strict decimal/identifier/call-expression bounds, source coordinates, and ambiguity/retraction behavior unchanged. Refuse multiple arguments, comma and initializer forms, and other unsupported shapes.
