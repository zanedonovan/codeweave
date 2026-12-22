# Refresh one exact client entry

See the [user commands and boundaries](../../docs/clients.md#refresh-a-moved-executable-without-reinstalling). The three source families below answer different questions:

* [Unchanged upstream test cases](original-observed.json): the entire TOML serializer group is 11 distinct declarations but **13 actual runtime cases** (two `it.each` tables). All 13 passed in original Vitest and with the original arguments passed unchanged to the Rust pure editor. The helper is an executable compiled from the same `managed_toml.rs` file used by ordinary production config editing, not a second parser or a writer to user configs. Four more reference-only global refresh/uninstall workflow cases passed on the original. There is deliberately **no native all-target sweep**, so no native result is claimed for those four. These are additional runs, not a revision of the [earlier install/prepare comparison](../installer_bodies/README.md).
* [Real native CLI](public-observed.json): 69 Linux controls exercised three temporary Codex, Antigravity and Pi profiles through discovery, install, preview, refresh, re-discovery and uninstall. Replacing a dummy old executable path changes only the parsed scalar, including when a sibling contains an identical string. Wrong DB/repo/args, extra or duplicate keys, unusual file metadata and link indirection cannot silently grant authority. The old launcher was never invoked. No client account, daemon, vendor model, macOS runner or production HOME was touched. Existing independent Pi-client integration is a separate check.
* Rust guards also exercised a last-moment inode replacement with byte-identical content, a replaced parent directory, set-ID refusal, missing-entry no-lock behavior, legacy config syntax and prior install/uninstall behavior. POSIX modes/group and xattr refusals are not a blanket ACL guarantee. An apply that actually writes retains a cooperative lock sidecar; failed staging leaves no temporary replacement.

Reproduce against the **clean built pinned upstream** at `0be8aa41994daa80a3f2262bed4c6ff12dc4494b` and an explicitly selected source checkout:

```sh
cargo build --locked -p spannercg --bin codeweave --example managed_toml_probe
cargo test --locked -p spannercg --lib lifecycle::config::refresh
cargo test --locked -p spannercg --test lifecycle_boundaries
python3 -B verification/refresh_client/original.py ../upstream target/debug/codeweave target/debug/examples/managed_toml_probe /tmp/refresh-bodies.json
python3 -B verification/refresh_client/public.py target/debug/codeweave /tmp/refresh-profiles.json
python3 -B verification/refresh_client/mutate.py . 9bee46b /tmp/refresh-mutations.json
```

All displayed application and test data are synthetic. Authored controls, duplicate-key denials, explicit truth conditions and immutable source/subject digests are recorded separately from vendor expectations. The observer inherits a caller-provided LLVM profile destination when the supplied executable is instrumented.
