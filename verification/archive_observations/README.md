# Archive source and symbol cursor

The [unchanged Vitest replay](candidate.json) covers all nine source-provider cases, both symbol-iterator cases, and the two complete foundation database groups (eight cases). Upstream: **19/19**. The Rust adapter: **12/19 raw** (42 static assertion expressions; the original and Rust lanes reached 45 and 37 matcher calls). Keep all seven failed rows in the raw comparison:

| Case | Difference |
| --- | --- |
| Source 80 | The current checkout was observed to differ; without retention the port returns no text, not the edited bytes. |
| Source 105 | No indexed row is **unindexed**, not an as-built file. |
| Source 124 | A parent-traversing name is rejected before the first assertion rather than represented as an absent file. Neither implementation returned outside bytes here. |
| Source 135 | The fixture uses a JS callback counter, not a component of the Rust API. Three explicit reads marshalled fresh inputs; this does not establish a native callback or database fetch count. |
| Source 150 | Request-wide prefetch is not implemented. The compatibility adapter rejects the request before any Rust call or original matcher. |
| Foundation 375 | The port has its actual schema version (4, not 10). |
| Foundation 399 | Native SQLite refused the missing reader without creating any files; its diagnostic does not match the upstream regular expression. |

Source 135 and 150 have explicit `native_exclusion` annotations for strict source-evidence accounting. The **12/17** native-observation subset is not a replacement for the raw 12/19; in particular missing prefetch is still missing functionality.

**What actually ran.** The source-provider test feeds its original synthetic record/hash/retained callbacks into an isolated native in-memory snapshot; the production SDK makes the source decision. Dedicated [real archive checks](controls.json) index and update a real checkout using the CLI and exercise the same SDK against its on-disk database. They cover same-size, same-mtime drift; explicit authorization vs archive-only; wrong repo root; missing/linked/config and over-limit sources; retained/opt-out; warm and independent fresh publication; and old/new SQLite readers. Optimization and a failed scoped delete were observed on one real database with two repositories, including successful recovery/removal of just one repository. The mutable checkout is not claimed to be atomic.

The original iterator lets JavaScript advance a native SQLite cursor one ID at a time; the synchronous nested ID lookup uses the same held Rust read transaction while the statement is open. The eager comparison independently reads the native bounded LocalGraph. Database lifecycle operations use a held native store, fixed SQLite operations on that handle, and an isolated cooperating transaction callback, not a driver-name emulation. The supplemental [Rust tests](native-tests.json) and [selected compiled mutants](mutations.json) are separate from all original assertions.

```sh
cargo build --offline --locked -p spannercg --features verification-probes --bin codeweave --example archive_observation_probe
python3 verification/archive_observations/run.py --upstream ../upstream --cli target/debug/codeweave --probe target/debug/examples/archive_observation_probe --out /tmp/paired.json
python3 verification/archive_observations/controls.py --cli target/debug/codeweave --probe target/debug/examples/archive_observation_probe --out /tmp/local.json
```
