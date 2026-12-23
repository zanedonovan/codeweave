# Local writer, checkout and archive boundaries

Three complete groups in `__tests__/security.test.ts` at upstream commit `0be8aa41994daa80a3f2262bed4c6ff12dc4494b`. This is not a security certification or an application-wide parity claim.

| Original group | Sites | Reference | Native |
|---|---:|---:|---:|
| FileLock | 8 | 8 | 2 |
| Symlink escape prevention | 11 | 11 | 5 |
| SQLite JSON.parse error boundaries | 3 | 3 | 0 |

The 38 static assertion sites resulted in 38 Vitest assertion calls on the reference and 25 on Rust. There are **7/22 asserted native passes**, not 8. On line 263, the ordinary native run returned successfully but made **zero** assertions: the only function was behind a directory link excluded from indexing. The linked-file control therefore uses an additional, real in-root function and an explicit checkout read. This control is not scored as a pass on the upstream body.

- The native writer lease is a kernel lock on a persistent, validated marker. The stale-PID-text and idempotent-release bodies pass; neither proves stale PID-based deletion. The other six check a PID string, marker deletion, or different error text. Test callbacks adapt the Rust RAII handle to the original JS calls.
- A regular existing file is eligible for a separately revision-verified read. A nonexistent path, link within the tree, or link into a sibling cannot be authorized by that existing-file operation. Native indexing does not implement the upstream external-link flag.
- The upstream expects separately writable `decorators`, edge `metadata`, and file `errors` SQL columns. SQLite on the Rust archive reports these columns absent **before those three bodies reach their first assertions**; the adapter never silently drops their malformed values. This is a raw schema/API mismatch, not a crash on a corrupt native graph. Separate tests check the native record shape and actual denial of inconsistent indexed identities.

The helper is an optional local fixture, not a service tool. It invokes production lease acquisition, no-follow regular-file admission and native Store publication/query. The ordinary CLI still requires a matching digest or admissible retained source before returning bytes. Both executable hashes and all adapter/driver source hashes are in `candidate.json`.

```sh
cargo build --locked -p spannercg --bin codeweave
cargo build --locked -p spannercg --features verification-probes --example file_boundary_probe
python3 verification/file_boundaries/run.py --upstream ../upstream \
  --cli target/debug/codeweave --probe target/debug/examples/file_boundary_probe --out /tmp/paired.json
python3 verification/file_boundaries/controls.py --cli target/debug/codeweave \
  --probe target/debug/examples/file_boundary_probe --out /tmp/controls.json
```

The Linux controls use owned temporary files and one child. They verify independent CLI contention while the kernel lock is held, recovery after child exit without unlinking, non-retained legitimate local source, exclusion of a sibling link, withdrawal/restore under sync, old-reader isolation and equality to a separately indexed archive. On the real database, a valid optional text annotation doesn't become authoritative; changing an authoritative duplicated name makes the SDK lookup fail without a partial answer. Repair restores it. No Windows behavior or filesystem-wide snapshot is inferred.

Two isolated range mutants are separately exercised by `mutate.py --ref <reviewed-source-sha> --out <json>`. It compiles the complete core crate from a local Git archive and requires the named real damaged-archive test to pass on unmodified source and fail on each mutated source; a build error never counts as a kill. The input is never the user's database.
