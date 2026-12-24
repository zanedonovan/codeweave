# Whole upstream bodies: file selection

The 14 selected Vitest cases execute their original assertions twice: against the original TypeScript APIs and against a temporary project indexed by the real Codeweave CLI. The reference worktree must be clean at `0be8aa41994daa80a3f2262bed4c6ff12dc4494b`; install its pinned dependencies first. Use Node with `node:sqlite`. The two original SQL getters use TEMP read-only schema views on native persisted facts. Runtime caches, cloud APIs and Android runtime are not tested.

```sh
cargo build --locked --bin codeweave
python3 verification/portable_bodies/run.py --upstream ../upstream \
  --binary target/debug/codeweave --out /tmp/portable-bodies.json --strict
cargo test --locked -p cg-indexer --test android_resource_selection
python3 -m unittest discover -s verification/portable_bodies -p test_runner.py
python3 verification/portable_bodies/mutate.py --root . --output /tmp/android-mutants.json
```

[Before](phase6-baseline.json): upstream 14/14, native 13/14. Android typed assets were published. [After](phase7-candidate.json): both 14/14 (candidate binary hashes in each receipt). [Three selected mutants](phase7-mutants.json) were killed by the two direct native controls. This does not cover every compiled branch or every original test. Android selection follows directory names, not an Android manifest; see the [scope and fallback](../../openspec/changes/expand-actual-compatibility-tests/design.md).

## Optional strict helper lifecycle

A verifier with an independently supervised direct process can supply
`lane(..., vitest_runner=OwnedVitestRunner(...))` from `owned_vitest.py`. This is
verification-only, not a Codeweave runtime dependency. The explicit runner
requires a canonical authenticated Node executable and digest, Linux x64,
the exact pinned Vitest/esbuild installation, an independent callback that
authenticates the complete source/dependency inventory before and after each
execution, and an executor that returns the
actual `GuardedResult` (unchanged `CompletedProcess`, direct leader PID,
drain, adopted-child census, and guard failure). It must not infer ownership
from the exit status. Inherited Node or dynamic-loader overrides are rejected.

The optional preload observes only the authenticated esbuild service of the
actual main Vitest CLI. At ordinary shutdown it invokes the already loaded
service's public stop API and waits for its real exit and close. A missing,
ambiguous or wrong-parent lifecycle receipt, changed process status, unsupported
runtime, external guard failure, or any adopted child rejects qualification.
It does not change original test files, aliases, config, assertion selection,
or the returned process status. Keep the actual lifecycle receipt and reporter
with the externally guarded command observations before retiring scratch.

Existing callers of `lane` retain the ordinary subprocess behavior. The
optional helper does not qualify a host guard or retroactively validate old
receipts; a modified verifier is a new harness identity and requires fresh
actual comparisons. Pure verifier controls:

```sh
python3 -B -m unittest discover -s verification/portable_bodies -p test_owned_vitest.py
```
