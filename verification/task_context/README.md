# Task context

Run the 17 unchanged declarations from upstream `context.test.ts` at `0be8aa41994daa80a3f2262bed4c6ff12dc4494b`. The reference reads its fixture checkout; the default port indexes without retaining source. A third, explicitly labeled lane indexes the same bytes with `--store-source`. Its result cannot replace the default result.

```sh
cargo build --locked -p spannercg --bin codeweave
python3 -B verification/task_context/original.py ../upstream target/debug/codeweave /tmp/context-test.json
python3 -B verification/task_context/public.py target/debug/codeweave /tmp/context-public.json
cargo test --locked -p cg-core --lib task_context
cargo test --locked -p cg-core --test graph_store task_context_stays_inside_selected_repo
```

The [development replay](original-observed.json) records actual Vitest assertion calls, test source and harness hashes. Reference: 17/17; port default: 14/17; explicit retention: 17/17. In the default lane, source extraction (line 168) and Markdown source blocks (264) failed assertions; the conditional body (365) ran zero assertions and received no credit. The retained lane's last body did execute its assertion. That assertion only checks the Markdown type; it does not prove a size limit.

[Separate public checks](public-observed.json) verify real call sites, positive roots, UTF‑8 byte caps, source opt-out/revocation, missing and protected content, oversized files, independent same-spelling repositories, unchanged default stdio inventory and same-revision evidence. With two connected synthetic snapshots the Rust integration test additionally requires an actual cross-repo SCIP edge from ordinary navigation and its absence from local context. No claim about runtime reachability, host token accounting or release qualification.
