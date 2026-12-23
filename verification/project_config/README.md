# Local embedded-scope config and full re-index

The [unchanged upstream tests](observed.json) passed **20/20 on the pinned original and 14/20 on Rust**. Nine config-reader and six config-writer bodies invoke an actual native process for every operation: no JS config cache or substitute policy. Five reindex bodies launch the real CLI (unchanged arguments, explicit single fixture repo and archive) and read persisted symbol/edge counts. The only other SQLite calls in the adapter are the fixture's two literal user-version PRAGMAs.

| Original cases that differ | Native result |
| --- | --- |
| include-ignored-config #52, 57, 62 | Rejects mixed or wrong field types and malformed JSON instead of treating them as empty or filtering invalid elements. |
| include-ignored-config #133 | Refuses to overwrite a malformed existing field. |
| index-command #82 | Actual nonempty counts (six symbols in this fixture) persist after reindex; output is structured JSON, not the English “6 symbols” string. |
| index-command #193 | Refuses the unknown schema marker `4242`. Does not silently discard a possibly shared archive. |

[Live CLI controls](controls.json) distinguish a real eligible embedded Git repo from a linked worktree and an explicitly excluded repo. They also check malformed/aliased metadata, lock contention, dry-run, no-op bytes, quiet publication, removal and the preserved future-version marker.

**Transaction regression:** the same [fault script](atomic.py) installed a test trigger rejecting the final provenance insert and held a second SQLite connection pinned to the prior graph. [Before the fix](atomic-before.json), a new reader saw the new graph with missing provenance despite a CLI error. [Afterward](atomic-after.json), old and fresh readers both see the previous graph and origin. This was checked for working-tree and immutable Git-object publications on the same archive inode, followed by a successful retry; a separate writer lock test covers contention. These authored controls are not counted as additional upstream passes.

```sh
cargo build --locked -p spannercg --bin codeweave
python3 verification/project_config/run.py --upstream ../upstream --cli target/debug/codeweave --out /tmp/paired.json
python3 verification/project_config/atomic.py --cli target/debug/codeweave --out /tmp/atomic.json
python3 verification/project_config/controls.py --cli target/debug/codeweave --out /tmp/controls.json
cargo test --locked -p cg-indexer --test recovery_report observed_provenance
cargo test --locked -p spannercg --test lifecycle project_config_refuses
cargo test --locked -p spannercg --test lifecycle immutable_commit_uses
```
