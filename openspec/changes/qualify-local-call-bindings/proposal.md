## Why

A same-file name match is not proof of lexical ownership. The frozen .67 graph assigns a top-level TypeScript function to calls through same-named parameters, local variables, assignment, callback arguments and catch bindings. The original resolver's injected graph fixtures also demonstrate why global name/score preference is not a source proof.

## What Changes

Add a scoped source veto for bare JS/TS calls that would otherwise use a same-file callable declaration after a nearer lexical binding intervenes. Keep the existing ordinary source, imported and compiler-owned paths; no general symbol evaluator or dynamic target claim. Reconcile this guard in full and supported selective publication. Record precise raw original matcher/body outcomes separately from genuine source-backed graph and compiler controls.
