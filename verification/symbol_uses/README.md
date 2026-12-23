# Portal symbol-use backend

The original suite has 22 asserted test bodies. Six helper and nine injected-store bodies are also executed against Rust. The seven graph-expansion/popularity bodies run only against the pinned original. None of those bodies opens the dashboard or checks a real database.

```sh
cargo build --locked -p cg-core --example portal_probe
cargo build --locked -p spannercg --bin codeweave
python3 -B verification/symbol_uses/original.py ../upstream target/debug/codeweave target/debug/examples/portal_probe /tmp/uses-bodies.json
python3 -B verification/symbol_uses/public.py target/debug/codeweave /tmp/uses-public.json
```

The public check independently indexes temporary files and compares revision-bound CLI pages with the authenticated HTTP endpoint. It also checks markup escaping, the default MCP inventory, candidate and source limits, absence of checkout fallback, and source policy. An occurrence is a lexical match in graph-related files; it is not evidence that the program calls the named symbol. Compare `original-observed.json` and `public-observed.json` for one measured Linux development binary. They are not release certificates or a GUI test.
