## Why

Generated gRPC fallback methods are not direct callers of an application server: matching `Send` by name across packages invents an execution path. Preserve the negative result on the pinned original while making a real, explicitly registered Go implementation navigable through source evidence.

## What Changes

Add a bounded declaration-to-registered-implementation relation backed by a generated registrar and same-module hand-written service registration. Limit the first slice to unambiguous unary signatures, ordinary constructors and static type identity. A literal fallback without registration MUST stay unlinked.

## Capabilities

- Modified: `graph-semantics` (source-grounded registered gRPC service navigation).

## Impact

Local static index and derived semantic edges only. No listener, RPC client, Cloud requirement, generated production code execution, or transitive application dependency scanning. Preserve compiler authority and existing call-kind meaning.
