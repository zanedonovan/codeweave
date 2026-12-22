# Vuex: a declared action context, not a global method-name match

The [pinned MIT-licensed source](https://github.com/cloudspannerecosystem/spannercg/blob/0be8aa41994daa80a3f2262bed4c6ff12dc4494b/__tests__/vue-store-extraction.test.ts) tests eight store functions and a real imported call. It does **not** assert the local mutation relationship: that extra assertion is ours, compared separately against the graphs emitted by both CLIs and a real Vuex store. The plain commands fixture is the negative control.

- `login → persistToken` is a direct JavaScript import/call. `logout → SET_TOKEN` is navigation to a **possible Vuex mutation handler** (graph kind `calls`, tag `vuex-dispatch`, binding `action-context`, operation `commit`, with the observed dispatch site). The local module object does not establish app registration. Proven cross-file store dispatch continues to require the actual imported store, module mapping and namespacing. No registration is inferred from filenames.
- A collection may be an inline map or a preceding, top-level, non-exported `const` object referenced exactly once by the module. Aliases, mutable/escaped/shared collections, nested callbacks, rebindings, arbitrary receivers/calls, spreads, nonliteral keys, nonlocal options, computed/duplicate/accessor handlers, and compiler-owned source do not supply a local target. Harmless reads and unrelated lexical shadows can cost recall by design. Only published function rows are referenced: the resolver is not a general JavaScript evaluator or Vuex plugin analyzer.
- [Vuex module namespacing](https://vuex.vuejs.org/guide/modules.html#namespacing) describes why local binding matters. For the unmodified action fixture, a real vuex@4.1.0 store mounted as `account` emits `account/SET_TOKEN`, changes account state and leaves the root alone. In a separate controlled variation, JavaScript spread supplies a third argument `{root:true}` even though only two argument nodes appear in the syntax tree. Vuex emits the unqualified root mutation, leaving account state unchanged. Such an invocation does not qualify for the local edge.
- `observed.json` retains source/binary digests, exact natural node endpoints, and runtime outcomes. These selected cases and mutations are not general precision, coverage, or production-runtime claims.

## Reproduce

From repository root, with the original TypeScript CLI built at `0be8aa41994daa80a3f2262bed4c6ff12dc4494b`, a frozen pre-change Rust executable, and npm/node:

```sh
cargo test --locked -p cg-indexer --test frontend_stores --test vuex_collections
cargo build --locked --bin codeweave
npm install --prefix /tmp/vuex-witness --ignore-scripts --no-fund --no-audit vuex@4.1.0
python3 verification/vuex_collections/observe.py ../original --baseline /path/to/e75ebbb/codeweave --binary target/debug/codeweave --vuex /tmp/vuex-witness/node_modules/vuex --out observed.json
python3 verification/vuex_collections/mutate.py --root . --target target --output mutations.json
openspec validate qualify-vuex-local-dispatch --strict
```

The vendor dependency is **not** added to Codeweave. Only the small public fixture is executed in the opt-in witness; indexing real projects never executes their JavaScript. If the change has been archived, consult the canonical merge and archive entry instead of validating it as active.
