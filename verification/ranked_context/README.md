# Typed explore and the upstream renderer

Build the actual CLI and the small probe calling the same production lexical functions, then replay both complete suites against the pinned, built upstream checkout:

```sh
cargo build --locked -p spannercg --bin codeweave -p cg-core --example context_policy
python3 -B verification/ranked_context/original.py ../upstream target/debug/codeweave target/debug/examples/context_policy /tmp/new-context-run
python3 -B verification/ranked_context/public.py target/debug/codeweave /tmp/new-context-run /tmp/context-protocol.json
```

The first command-line verifier uses the unmodified Vitest assertions and captures the actual source fixtures they create. Its receipt pins the executable, helper, complete suites, fixtures and adapters. The second requires these exact fixture and executable hashes, checks typed results from the CLI and the live stdio server independently of Markdown, and reports qualified call sites, snippet bytes, scopes and explicit counterexamples. Four additional negative checks use disposable database copies to withhold one site's qualifiers, column or publication certificate. They are not original source tests or additional positive evidence.

On the working Linux integration (original-observed.json, public-observed.json): original 21/21, native 12/21. One source-manifest case reads an unindexed local manifest upstream; the port does not. Eight raw failures require upstream Markdown sections or a handoff marker; the port returns a structured document and does not synthesize upstream formatting. One negative marker assertion passed on JSON but does not prove formatting compatibility. Separately, 59/59 structured checks passed. These are local observations, not an installed release, complete parity or token savings.
