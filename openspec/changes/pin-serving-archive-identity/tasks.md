- [x] Verify and expose explicit identity comparison and read-only refresh on an open native archive.
- [x] Pin remote reads, supervised writes and writer lease to approved identities; do not reopen by path for each sync.
- [x] Exercise real replacement, aliases, invalid archive, pending and concurrent reads, fail-closed serving, explicit restart and preserved unrelated contents.
- [x] Replay unchanged original db-reopen-on-replace cases: six declarations, five applicable on Linux, one explicitly Windows-only. Record exact result; no unsupported WAL or runtime claims.
- [ ] Independent read-only review and final immutable validation.

Evidence: product `ada0405`; two native `damaged_archives::archive_restore` tests, `verification/reopen_bodies/{observed-linux,observed-daemon-linux}.json`. Five original reference and five native cases passed on Linux; the sixth is Windows-only. Read-only product review passed. Independent composite replay, not an author-side receipt, is the remaining acceptance gate.
