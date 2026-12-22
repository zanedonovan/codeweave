# Update selected code, not the whole checkout

```sh
codeweave --db graph.sqlite --repo sandbox index ./project
codeweave --db graph.sqlite --repo sandbox sync ./project --path src/api.ts --path src/greeter.ts
codeweave --db graph.sqlite --repo sandbox changes ./project
```

Use a normal full index first. `--path` means a canonical relative *file*, not a glob or directory. The explicit local sync reads only those live source files and checks relevant ancestor/manifest metadata; it never secretly runs full sync. Absence of a requested file counts as a checked path. Duplicate selections count once. Unchanged files use their last published raw graph and source-free binding evidence, so a dirty unrelated buffer does not leak into the revision. Links across the logical graph are recalculated and the graph/evidence are published together under a revision check. The relationship pass and replacement still scale with graph size; this is not a constant-time graph patch or an OS watch guarantee.

**First supported profile:** checked, ordinary `.ts`/ `.js` modules using simple function/class declarations, relative ESM imports/reexports, and a bounded expression grammar. No user include/exclude settings, ignore-file or package/compiler configuration in covered locations, nonportable paths, retained source, SCIP, opaque syntax/framework sites, or mixed-language graph. Defaults and selected paths must be stable; symlinks/non-regular/hard-linked selected sources and unsupported policy fail closed. For an unsupported project use a *separate requested* full `sync` attempt; reviews/evidence are preserved on failure. The default profile for `watch` stays full. A bare name in an ES module is not assumed to be another file's export.

For a simple `const h = new Imported(); return h.method();` in a niladic function, navigation can identify the unique declared public instance method when constructor, import, alias/reexport and target evidence agree. It is not a runtime dispatch claim or general TypeScript type inference.

`status.resolutionHealth` measures eligible native reference rows, rows actually visited by resolution, and rows left pending. It is scoped to the atomically published revision, not a monitor of a writer in flight. Unknown/legacy has no receipt. Attempted references may remain unresolved; published graph facts and binding evidence retain symbol and path names but no additional source bodies. These are not guarantees that an identifier or a docstring can never contain sensitive text.
