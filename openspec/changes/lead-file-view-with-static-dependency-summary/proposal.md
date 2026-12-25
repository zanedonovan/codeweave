## Why

An indexed file view already returns the paths of local dependent files, but explicit Markdown puts their summary after the source and symbols. For a small edit the agent should see the static impact first. The unchanged SpannerCG file-view declaration at `__tests__/node-file-view.test.ts:76` checks for `used by 1 file: src/b.ts` and the actual retained source. P46's actual reference replay passed this declaration; the retained Markdown replay failed its first assertion.

## What Changes

- Lead explicit Markdown file views with a bounded static dependency summary derived exclusively from the held `localDependentFiles` and `dependentFilesTruncated` fields.
- Present a single complete, safely bounded dependent path in that summary when possible, without duplicating it in the dependency list.
- Preserve whole escaped dependency rows and honest incomplete counts when paths cannot be shown inline.

## Capabilities

- cli-mcp: add a file-view requirement to the explicitly selected indexed Markdown presentation.

## Impact

Presentation in the file branch of the existing node renderer only. No indexing, graph semantics, SQL, query schema, source access, source retention, fenced windows, default JSON, transport, tool grants or explore changes. This is an opt-in presentation compatibility change, not a claim of overall raw parity.
