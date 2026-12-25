# Local checkout CLI compatibility

The pinned original and the observed Linux debug binary were both run on the eight original CLI output/error predicates. Both runs index local, source-less fixtures. Only the explicit checkout option changes between profiles:

|CLI under test|Literal predicate cases passing|
|---|---:|
|Original TypeScript CLI (pinned 0be8aa41), original -p|8 / 8|
|Codeweave, explicit -p local compatibility|8 / 8|
|Same Codeweave binary, default native envelope (no -p)|2 / 8|

[Explicit profile](observations/explicit.json) and [native comparison](observations/native.json) record the identical binary SHA-256, inputs, source declaration hashes and each predicate. This is semantic compatibility on eight examples, **not** identical scores, all upstream CLI behaviors, or a full regression run at the final product commit. The candidate should repeat this on its own artifact.

```sh
python3 verification/quality/cli_assertions.py /path/to/built/upstream /path/to/codeweave --port-profile upstream-local --out /tmp/explicit.json
python3 verification/quality/cli_assertions.py /path/to/built/upstream /path/to/codeweave --out /tmp/native.json   # native intentionally differs
cargo test --locked --offline -p spannercg --test checkout_profile --test reader_cli --test local_compatibility --test workflow
python3 verification/quality/mutate_checkout.py --out /tmp/authority-mutations.json
```

All seven checkout tests and sixteen existing native CLI/workflow tests passed locally (7 + 2 + 4 + 10). These include real child processes, a completed MCP handshake and an actual FIFO. [Selected mutation results](observations/mutation.json) separately cover a small isolated Rust build using the exact production descriptor-reader and safe-root implementation; three previously passing tests detected all three selected changes. This is not a full-workspace mutation rate or LLVM coverage. No hosted CI or macOS run is claimed here.

Current isolated authority runs copy the complete production
`crates/cli/src/root_guard.rs`, `crates/cli/src/compat/checkout.rs`, and
`crates/indexer/src/checkout_identity.rs` plus
the exact named tests into their temporary crate. The receipt binds every
module's full bytes and the indexer's production re-export wiring; it does not
extract Rust functions by formatting or
reuse an old `lib.rs:safe_root` digest. Historical observations remain
historical and cannot qualify a moved module. The isolated crate aliases its own
name to `cg_indexer` so checkout.rs calls the copied real production identity
module; no substitute implementation is used. The digest inequality and inode
mutations target their current guard locations.
