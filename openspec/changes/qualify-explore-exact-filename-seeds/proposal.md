# Qualify Explore exact-filename seeds

## Why
On the same pinned upstream corpus, `widget.ts` and `src/widget.ts` return only the isolated widget file. The native ordinary Explore admits unrelated files and functions because it ORs the extension and directory terms across the names FTS index. An unrelated widget is also returned for a real checkout test or payment query.

## What Changes
- Restrict weak lexical seed generation for verified, single literal indexed filenames with short extensions, before the candidate budget.
- Preserve exact file and declaration identity, meaningful filename stems, explicit path priority, true short declaration hits and graph relationships.
- Leave ordinary symbol search, structured queries, absent paths and task-context behavior unchanged.
