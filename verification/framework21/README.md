# Framework mounts and Swift source evidence

The 24 selected upstream test bodies (42 static assertion sites) run unchanged against SpannerCG commit `0be8aa41994daa80a3f2262bed4c6ff12dc4494b`. The two lanes use Vitest with an executed-assertion gate. `run.py` anchors native import aliases exactly, runs the actual Rust inspector or public CLI, and records the upstream blob, adapter and binary hashes. It does not convert an injected name into a declaration.

| Source group | Original | Rust | What the comparison measures |
|---|---:|---:|---|
| Nest detection, resolution and post-extraction | 13/13 | 7/13 | The synthetic provider lookup and five route rewrites lack a usable, scoped source chain. An idempotence/no-update assertion is weak when there was no proven initial mount. |
| Vapor | 5/5 | 4/5 | The original drops a nonliteral component. The Rust inspector refuses to shorten that URL. |
| Svelte | 1/1 | 1/1 | The original asserts only response shape. A separate unit test checks a page path and non-pages. |
| Astro | 3/3 | 1/3 | A framework-specific lexical spelling isn't a definition. Two original claims have no source. |
| Swift cross-file wrapper use | 2/2 | 0/2 | No SwiftPM target declaration in either original. Corrected project tests do not alter this score. |

The default query keeps a controller's bare route identity and handler reference. If source proves a mount, `node` additionally shows `declaredMount.path`, the file and UTF-16 position of the target-module occurrence, and `runtimeVerified: false`. There is no new direct call or deployed URL. Unsupported TS project resolution, ambiguous module sites/exports, missing controller, config edits and compiler ownership are not resolved by spelling. The project manifest probe in this slice is Unix-only. Dynamic routers, workspace managers, non-pinned Nest dependency declarations, arbitrary re-exports, providers, unknown decorators and computed prefixes are outside the verified fragment.

For Swift, only an inert, literal Package.swift target list for conventional `Sources/<Target>` is recognized. Clean supported source in the same indexed target and unique wrapper/metatype declarations are required; unknown imports, nested/conditional types, invalid or duplicate declarations and compiler-owned files conservatively suppress this heuristic. References describe the spelling of a property attribute or its explicit `Type.self` argument, not actual compilation, declaration expansion or runtime behavior. The Swift compiler was not used. No repository's manifest or framework code was executed by Codeweave.

## Reproduce

From the repository root, with the original checkout and local CLI/test binaries available:

```sh
cargo test --locked -p cg-indexer --test react_routes
python3 verification/framework21/run.py "$UPSTREAM" "$INSPECT_ROUTES" "$CLI" raw.json
python3 verification/framework21/public.py "$PREVIOUS_CLI" "$CLI" public.json
python3 verification/framework21/mutate.py . target/debug mutations.json
```

For the independent SDK control, copy `runtime/package.json` and `runtime/package-lock.json` to an isolated empty directory, install with `npm ci --ignore-scripts --no-audit --no-fund`, and run `python3 verification/framework21/runtime.py "$SDK_DIR" sdk.json`. The project-owned input is typechecked by TypeScript 5.8.3, actual Nest 11.1.3 decorators are evaluated in memory, and the installed SDK's path flattener is queried. No DI container, application server or HTTP listener is started. The control confirms two nested mount paths, the registered controllers and method metadata, and the absence of RouterModule.forChild in the pinned package.

`public.json` records a real unchanged checkout across the old/new CLI, independent fresh index, and no-op; the verifier also checks missing-controller, nonexistent API, TS path override, and restoration against fresh archives, retaining original handler IDs. Only the old executable's coverage environment is redirected. `mutations.json` is a selected compiling-fault control, not a global mutation score.
