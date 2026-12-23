## Decisions
1. Keep the existing release contract `codeweave <Cargo version>` for all version forms. Only a sole `-v` or `-version` is a top-level alias: never strip tokens after subcommands or `--`. Keep the actual self-hosted serve command visible.
2. Global no-color is valid before and after read commands. JSON never turns into terminal styling, even under FORCE_COLOR; forced coloring is not a new output mode. Repository selection names an index within the selected SQLite archive, not a Google instance, ACL or checkout.
3. Serving stdio is read-only and never starts a watcher. An explicit no-watch switch affirms that existing behavior. Client roots are not a host filesystem grant. Preserve SDK handshake ordering and actual protocol failures.
## Verification
Run five complete pinned upstream suites with real child processes, explicit temp homes and actual graphs. Bind parameterized runtime labels to literal source arrays, preserve the original package.json comparison. Track reached assertions, native typed controls and selected mutations separately; EOF/timeout in an unchanged test is not a pass.
