# Public file windows and declared symbol navigation

Against pinned reference `0be8aa41994daa80a3f2262bed4c6ff12dc4494b`. This gate does not pretend our compact JSON is upstream Markdown. It does not measure token savings.

| Lane | What actually ran | Result |
| --- | --- | --- |
| Complete unchanged TypeScript bodies | 9 file views + 11 symbol lookups, 50 static expect sites. Cold fixture setup, actual original library and handler. | 20/20 reference |
| The very same unedited bodies via local Rust | Real SQLite index with explicit retention, real MCP stdio content, transparent projections for two symbol helper APIs. No Markdown rewritten to pass tests. | 5/20 old literal; 12/20 stage (2/9 file, 10/11 symbol) |
| Independently specified native data contract | The exact same pinned fixture setup statements, then actual structured RPC answers; all 20 concerns individually attributed to original title and line. | 20/20 |
| Native CLI controls | Slash-qualified ID; paged display; nonretained ordinary checkout verified; nonretained config shows full key and withholds benign test value. | 4/4 |

Eight *literal* bodies remain red: seven original header/line-prefix/EOF/symbol-map/miss presentations on files, plus the distinct overload summary format. These are not eight extra semantic passes. Evidence JSON includes titles, expected-site counts, statuses, source and binary hashes. Both after-lanes ran on the same saved executable. The combined release gate should rerun on its named immutable candidate.

The big fixture's 2,004 logical lines include its terminal empty line. The three-line example returns the exact 1000–1002 source text. The byte cap bounds the returned snippet, not SQLite retrieval or the memory required to count logical lines in retained source. The default 48 KiB source cap displays a partial line 1944; `byteTruncated` flags that last line. An empty retained file is one logical empty line; missing, ambiguous, past-end, not-retained and withheld are distinct. The file query does not load source for a symbol map or restricted file. Local `node -p … --file …` may verify an ordinary checkout if source was not retained; MCP does not read it. Local `-p` uses slashes in a positional string as file selection; use canonical CLI without `-p` or MCP for slash-qualified symbols, or spell a local symbol with `::`. These display rules do not imply deletion of explicitly retained bytes or disable deliberate raw access.

A Rust alias is generated only for one supported declared item reached from a recognized Cargo root by unambiguous module declarations. Two roots permit two answers; use file/line to select. A shadowing basename, conditional/ambiguous module or compiler-owned ancestor is not a declaration alias. The source-only path is not a symbol ID, export, visibility check or claim of complete name resolution. A caller that deliberately applies its own graph snapshot is its own metadata producer: a lookup cannot authenticate assertions supplied by that producer. The existing bounded Cargo resolver accepts editions 2018, 2021 and 2024, not the pre-extern-prelude default 2015. Class method lookups continue to use existing indexed qualified names.

Six selected compiled faults in source-window boundaries and anchored Rust identity were killed on immutable `d8374bd` following a clean 10-test baseline. See `mutations.json`; this is not coverage of all resolver code.

## Reproduce

Install the upstream dependencies at the pinned revision (`npm ci`; Node with SQLite); build the original if required by its package. From this checkout:

```sh
cargo build --locked -p spannercg --bin codeweave
cargo test --locked -p cg-core --test contract_boundaries
cargo test --locked -p cg-core --lib file_window
cargo test --locked -p cg-indexer --test rust_modules
python3 verification/file_views/original_bodies.py ../upstream target/debug/codeweave /tmp/file-bodies.json
python3 verification/file_views/semantic.py ../upstream target/debug/codeweave /tmp/file-semantic.json --strict
python3 verification/file_views/mutate.py . HEAD /tmp/file-mutants.json
```

All config strings are harmless original fixture data. `verification/config_navigation` independently tests the broader protected-display policy. A passing example here is not a proof about all config serializers or arbitrary stored snapshots.
