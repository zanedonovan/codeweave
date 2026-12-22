# Static Sidekiq and Nix option wiring

Both are repo-local **heuristics**, not Ruby runtime resolution or a Nix module evaluator. No gem installation, Nix evaluation, network access or retention of whole source is needed.

* **Sidekiq:** parse actual Ruby AST, including the direct class-body `include Sidekiq::Worker` or `::Sidekiq::Job`, directly owned instance `perform`, statically named enqueue receiver and enclosing method. Resolve constants through exact namespaces, not globally unique leaf names; ignore strings, comments, ActiveJob, receiver variables, absent registrations and reopened/conflicting classes. Deduplicate by caller/target at the **first** enqueue line. Cap 80 unique edges per caller file. Heuristic: does not evaluate arbitrary autoloads, mixins/aliases, class inheritance or runtime constant rebinding. A project-defined replacement for Sidekiq's constant is indistinguishable by name alone.
* **Nix:** walk returned attrsets, flat and nested option declarations, config writes, and literal `mkIf` / `mkMerge` branches, including named/quoted property segments. Longest unique option prefix of 2–6 segments decides. An ambiguous longest prefix never falls back to a shorter option; interpolations preserve only the static prefix. Do not treat discarded `let` locals, default/example bodies or submodule-private options as global writes. Literal-name wrappers are heuristic: `with`-rebinding and unrelated uncomposed module sets are not evaluated.

[Paired real CLI observation](observed.json), same 11 inert files and official upstream pin. Eight exact edge rows agree. The original additionally linked five cases from `inert()` (string literal, spurious class candidates) and a binding in an unused Nix `let` value. The Rust pass additionally linked (1) a worker using the absolute Ruby mixin and (2) the `enabled` leaf inside the literal write to `company.billing.jobs.invoice` to the enclosing `jobs` option. That second edge is intentionally **more granular** than upstream, not proof of higher real-world precision. Neither total is a general recall score. In the independent original-positive matrix the native port recovered the four Sidekiq enqueue endpoints and one option endpoint, with two additional nested option leaves. Reindex tests check reopened/deleted worker classes, ambiguous option removed, and sources absent in the stored snapshot.

```sh
cargo test --locked --offline -p cg-indexer --test sidekiq_nix
python3 verification/sidekiq_nix/paired.py --binary target/debug/codeweave \
  --upstream /path/to/built-original --output /tmp/paired.json
cmp verification/sidekiq_nix/observed.json /tmp/paired.json
python3 verification/sidekiq_nix/mutate.py --root . --target target --output /tmp/mutants.json
```

[Six targeted mutations](mutations.json) cover accepting the wrong worker membership/method, retaining the last instead of first enqueue, choosing the wrong prefix, falling through ambiguity and dropping quoted static options. Compiler errors do not count as kills.
