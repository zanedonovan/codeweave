# JSX navigation: source facts, not imperative calls

The input captures four complete original HOC cases from Google's MIT-licensed SpannerCG (including each beforeEach manifest) and its original JSX Router case. The runner verifies upstream commit 0be8aa4 and the fixture JSON against the literal original sources before indexing. A sixth, explicitly amended case imports the previously unbound memo and forwardRef names. No fixture application executes. All three executables run the same inputs.

| Witness | Previous Rust | This Rust change | Original |
|---|---|---|---|
| Page returns an imported Button JSX tag | No owner edge; callers omits Page | One tagged reference, both callers and impact reach Page | Tagged call; callers and impact reach Page |
| AppRoutes uses Home in a route | Navigable reference | One tagged owner reference plus a separate /home route reference; no imperative call | Tagged call plus separate route relationship |
| Static wrapper declarations on literal source | 7 components by spelling | 3 source-bound; 4 undeclared wrapper spellings remain constants | 7 by spelling |
| Same declarations, with missing imports added | 7 | 7 | 7 |
| Widget actually invokes useThing | Calls at line 4 | Calls at line 4 | Calls at line 4 |
| Ordinary PascalCase constants and lowercase cache | Not components | Not components | Not components |

This deliberately avoids arguing that an absent declaration is a verified React binding, or that a JSX value definitely mounts at runtime. Top-level source-bound named/namespace wrappers and directly evidenced render functions are supported. No runtime, arbitrary user HOCs, ambient globals, dynamic property tracking, bundle execution or complete JSX control-flow analysis is claimed. Some legitimate patterns will abstain. A route can retain its separate static component reference when the component implementation is not proven. There is no Google runtime or service dependency.

```sh
cargo test --locked -p cg-indexer --test jsx_render --test react_routes
cargo build --locked -p spannercg --bin codeweave
python3 verification/jsx_render/observe.py ../upstream PATH_TO_PREVIOUS_CODEWEAVE target/debug/codeweave out.json
python3 verification/jsx_render/mutate.py --root . --target target --output mutant-out.json
```

The previous executable is the pre-change phase-six binary; receipt hashes and exact line/column/kind relations are recorded in observed.json. The comparison is bounded to these fixtures and predicates, not whole-project behavioral parity.
