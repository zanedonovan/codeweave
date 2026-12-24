## Why

A project directory notification does not reliably observe a write via another hard link to an indexed source inode. If a distinct source file is then edited, a previously certified selective watcher publication can retain a demonstrably suspect declaration for the linked file. The unchanged historical `verification/watch_storage/control.py` line 51 exposes the missing caller after that sequence.

## What Changes

For automatic watcher batches only, check bounded nofollow metadata of previously published ordinary source names outside the selected event set, through the same held checkout directory. A multiply-linked regular file or exhausted check budget requires ordinary full reconciliation; unsafe identity or unreadable metadata does not authorize extra reads. Explicit manual `sync --path` retains its existing selected-source contract.

## Capabilities

### Modified Capabilities
- cli-mcp: conservative reconciliation of an automatic watcher batch when known unselected source inodes may have another name.

## Impact

No new source provider, alias lookup, symlink following, database schema, durable proof shape, MCP tool, manual scope expansion or retention change. Existing full publication remains transactionally guarded. A metadata sample neither certifies current checkout content nor guarantees delivery of an outside-name event.
