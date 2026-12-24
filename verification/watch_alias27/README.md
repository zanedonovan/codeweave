# Watcher-only linked inode fallback (phase 27)

OpenSpec: `guard-watcher-aliased-sources`; scoped product commit
`1ff432c8bd5dcb23e0a1b238b185a839a1b3d69a`. No schema or indexer
derivation change is required for this admission policy. The prior graph
proof is reused only after the new automatic watcher check.

Run with an immutable CLI and its actual watcher queue helper:

```sh
cargo build --offline --locked -p spannercg --features verification-probes \
  --bin codeweave --example watch_queue_probe
python3 verification/watch_alias27/history.py --old OLD_CLI \
  --candidate NEW_CLI --out history.json
python3 verification/watch_alias27/controls.py --cli NEW_CLI --out controls.json
python3 verification/watch_alias27/repeats.py --upstream ../upstream \
  --cli NEW_CLI --probe NEW_WATCH_QUEUE_PROBE \
  --prior verification/quality/3f9f53f --out repeats.json
cargo test --offline --locked -p cg-indexer --lib selective::policy::watch_tests
cargo test --offline --locked -p spannercg --lib automatic_alias_admission_falls_back_but_manual_scope_does_not
```

The owner preflight CLI was
`92a44e58de174c2e465f85f3f2bb00577582a7a42cd01f5cefe2acb9bf328f0e`,
watch queue probe
`385bfc50dd8e7cc103a22a71673bb3540e288f4b765020325632f99a11ae40bc`.
Other owners' later integrated changes and the final candidate are separate.

- `historical-baseline.json`: independently measured old .69 binary SHA
  `842c4881d1fa39f8fdb82c7a1db62a36752fa7541b101bf082b59eb2fbbbb767`
  fails the unchanged authored `watch_storage/control.py` at line 51.
- `history-preflight.json`: reruns that exact old failure and executes the
  same unchanged script on the actual corrected CLI. The outside-name
  write still produces no indexed change before an independently delivered
  checkout notification; the subsequent automatic reconciliation publishes
  the new symbol and its only genuine incoming caller in `entry.ts`, not
  the same-name noncalling decoy. This is a repaired historical authored
  control, **not** an upstream declaration or new parity credit.
- `controls-preflight.json`: five real Linux filesystem/process/SQLite
  observations. An alias created after watcher startup remains unobserved
  without an in-root event. The subsequent full attempt triggers a real
  late SQLite provenance-insert fault, leaving pinned and fresh readers
  unchanged; the bounded queued retry publishes in full mode without another
  checkout write. After the outside link is removed, an ordinary scoped
  publication succeeds without reading a malformed, unselected source.
  Explicit manual selected scope still touches only named source and refuses
  a selected hard link; strict full indexing of malformed input still fails
  atomically. Outside symlink and linked config do not grant source authority.
  These are actual temporary fixture outcomes, not a claim that every link
  transition is observed on all platforms.
- `repeats-preflight.json`: eight already-measured original bodies, 23 static
  expect expressions; original **8/8**, native **8/8**. Pinned file bytes,
  exact AST source identities and previous .69 report digests are validated
  against immutable Git blobs. The historical adapters are unchanged.
  Watcher injected-callback fixture assertions are distinct from the actual
  host notifications demonstrated above. No new denominator credit.
- `native-tests.json`: actual three policy tests plus the CLI publication
  integration unit, covering independent path-count/byte/component budgets,
  known alias/missing metadata, nonregular and symlink refusals, both orderings
  of safe fallback vs unsafe error, replaced-root refusal, direct manual
  selection and actual full/scoped publication.

The operator documentation explains the cap and sampling limitation. A
subsequent unobserved outside write or link transition can still leave the
archive older than the checkout; only full reconciliation recovers that.
No source retention, out-of-root lookup, automatic manual-command broadening,
or global source-currentness claim was introduced.

`mutations.json` compiles the actual scoped source in an isolated indexer
target: both named pre-mutation tests pass and both selected mutants are
killed (actual assertion failures, exit 101). One disables the nlink veto;
the other allows an aliased name to mask a later unsafe leaf. The temporary
target was retired on completion.

An initial live-driver assertion compared an unquoted revision with the
actual JSON-quoted log; that run already showed successful full publication.
Only the verifier's log serialization comparison was corrected. The repeated
full control was then green on the same CLI.

Final stamped `.70` product `8a76e8fd5ec0ea018b90284bb12c0790a402f70c`
(tree `df976dd2621a9adf068f66f2964c9075c54c858b`).
CLI SHA `f0749c3d0eed81a5e2c008cc7e31d1c9bc8fac0bc3912ddb24ebbe9fec2d5353`,
watch queue probe SHA
`7aae4139d3a56cd43083fa9856101002ffe13faffa737e02be8c3b07e6a9df40`.
The actual final `history.json`, `controls.json`, and `repeats.json` report
the same outcomes as preflight (verified equality excluding executable
identities). Exact unchanged historical line51 old rc1/new rc0, five live
controls and all eight original repeats on both engines. No additional
original denominator credit. Final independent workspace-wide qualification
remains separate.
