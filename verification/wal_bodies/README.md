# SQLite crash recovery

Nine unchanged upstream tests in three full groups: [pinned JavaScript test outcomes and native Rust outcomes](observed.json). The original SIGKILL tests run unchanged on both sides: two child writers grow a WAL, exit without clean database close, and a native **writable** open reclaims space while the connection remains open. The tests verify retained rows and WAL file size, not JS worker-thread scheduling. This is native library evidence, not nine public CLI cases.

An [additional actual CLI control](controls.json) crashes a writer after eight committed rows and during a sixteen-row transaction. Read-only `archive-info` and `node` preserve the entire WAL byte-for-byte; an independent idle connection prevents an incidental clean last-close from masquerading as writer-open recovery. `setup` then reclaims space with all eight committed rows, zero uncommitted rows, and original graph source/revision intact. Rejecting a second, foreign archive leaves its primary file and WAL byte-identical. Native tests in `crates/core/tests/cancelled_publication.rs` exercise a *pinned* reader, not merely an idle connection, and aliases/replaced archives.

The adapter sends actual fixture inputs to a verification-only Rust process over the previously audited isolated fixture transport. It accepts known operations only, and executes real SQLite reads/writes. No arbitrary SQL service, forced checkpoint on ordinary readers, Spanner write groups or claims about I/O savings.

```sh
cargo build --locked -p cg-core --example wal_recovery_probe --features verification-probes
python3 verification/wal_bodies/run.py --upstream ../upstream --probe target/debug/examples/wal_recovery_probe --out /tmp/paired-wal.json --strict
cargo build --locked --bin codeweave
python3 verification/wal_bodies/control.py --cli target/debug/codeweave --out /tmp/crash-wal.json
```
