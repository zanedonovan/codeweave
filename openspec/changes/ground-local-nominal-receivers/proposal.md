## Why
A fixed 32-row pinned source audit misses Python and Rust calls through locally constructed values and typed borrows. Its C# example calls a private method; its separately corrected public version should be navigable without turning the invalid original into a hit.
## What Changes
Add source-only local nominal receiver evidence and maintain the fixed 32-row ledger. Strengthen existing factory and Cargo input rejection tests.
## Impact
Local, native indexing; no runtime, network or compiler dependency added to the product. Compiler checks are for acceptance only.
