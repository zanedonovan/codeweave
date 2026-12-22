# Optional daemon, local writers and Git identity

**No daemon is required.** A one-shot `index`/`sync` and many read-only stdio MCP services are sufficient. Enable the foreground daemon only for continuous refresh plus shared MCP; the background OS service is the operator's choice.

```sh
# Private high-entropy token file, mode 0600. Keep it outside the checkout.
codeweave --db /absolute/graph.sqlite --repo billing daemon /absolute/checkout \
  --listen 127.0.0.1:7317 --token-file /absolute/token --dashboard
codeweave --db /absolute/graph.sqlite writer-status
codeweave connect --url http://127.0.0.1:7317/mcp --token-file /absolute/token
```

* For a watcher **without networking**, use `watch /absolute/checkout` instead. Neither mode self-installs or rewrites Git hooks. Each foreground process watches one checkout per graph DB (one single-writer queue for that database). Other indexed repos in the same DB remain readable but are not automatically watched.
* `SPANNERCG_NO_WATCH=1` disables explicit `watch` and `daemon` startup before archive creation or endpoint binding. Native Linux roots under WSL's `/mnt/<drive>` are skipped unless `SPANNERCG_FORCE_WATCH=1`; explicit disable always wins. One-shot indexing and reading remain available.
* `codeweave --db /absolute/graph.sqlite archive-info` opens an existing graph read-only and reports the driver, SQLite version, journal mode and busy timeout **on that connection**. It is not a checkpoint command and is not exposed over MCP.
* Kernel notifications (inotify on Linux, notify's macOS backend) do not follow symlinks. At most two distinct named paths use a quiet window of `min(--debounce-ms, 300 ms)`; larger bursts or event gaps use the configured quiet window (400 ms by default). Scheduling keeps up to 256 root-relative path hints of at most 1,024 UTF-8 bytes each, then collapses to a full-rescan marker. A small batch of ordinary existing JS/TS files can publish by name when the previous archive proves the scoped profile and the held checkout still matches. Unsupported profiles, missing paths, directories, unknown hints or overflow trigger a full scan; storage and ownership faults are not permission to broaden a failed read. A full reconciliation is still periodic even during continuous successful scoped updates. New events during a scan remain pending. A failed or busy scan keeps the previous revision and retries with backoff; after five prompt retries, another failure retains one full-repair intent and retries at the shorter of the periodic interval and 30 seconds. A competing SQLite writer is not reported as a successful publication or a user-code error. The absence of observed changes is **not** a claim that the checkout matches the archive. Pending paths are neither persisted nor sent to MCP clients. A full watcher scan records working-copy provenance without running Git; a scoped publication marks selected paths only. Neither implies a globally clean checkout. `--reconcile-secs` (300 s) ensures recovery after overflows/missed notifications, ignored events and out-of-tree SCIP artifact updates. Files inaccessible or broken settings/overlays cause an error; an existing good revision is not replaced on indexing failure. If the root directory identity changes, validate the checkout and restart the watcher to restore prompt notifications. Unsupported remote filesystems may not deliver reliable notifications.
* Participating CLI writers take an OS advisory lock on `<db>.writer.lock`, never a PID-only test. Keep that small file in place, including between runs/crashes. Do not copy/move live DB files or run with hard-linked alternate DB filenames. SQLite WAL supplies atomic replacement and repeatable read transactions even for library callers not participating in the advisory lock.
* SIGINT/SIGTERM stop new work; any current synchronous index finishes, HTTP gets a bounded graceful-shutdown window. A hard kill releases the lease. A restart always rescans the checkout. Remote MCP and the optional status dashboard are read-only and bearer-protected. The shared token can read **all indexed repos**; use separate DBs/services for tenants. Plain HTTP binds only on loopback.
* Linux example is [systemd user unit](service/codeweave.service.example); macOS [launchd user agent](service/local.codeweave.plist.example). Replace **every** placeholder; use absolute binary/config paths. They are templates, not an installer. Pick only one supervisor. Do not put secret contents in unit/plist or argv.

## Replacing or restoring an archive

On Linux/macOS, HTTP serving opens a finite pool of read-only SQLite connections at startup. The daemon keeps its writer and advisory lock open. These handles see new committed revisions in the **same database**; they do not follow a pathname into another database. If the service observes that the archive, its parent directory or the writer lease no longer identifies the approved files, it refuses further archive reads and writes until restarted. Moving the old files back does not clear an observed refusal. A read or already-running transaction on the original database is not a transaction on its replacement.

For a restore, stop the service, use SQLite backup/restore procedures (do not copy a live main file without its WAL), verify the intended archive and token file, and restart. Choose a new token if the authorized readers change; restart alone does not rotate it. On platforms without these Unix identity checks, supervised operation and identity-bound HTTP serving are unavailable; one-shot indexing does not require this facility. No PID-based reaper, auto-rebind or account-specific access model is implied.

Local programs can opt into `cg_core::ReadOnlyArchive`. `path_state()` distinguishes the same archive, a missing path and a replacement. `reopen_if_replaced()` is explicit: it validates a new graph in read-only mode before switching. Missing files are not created; an invalid candidate leaves the old handle in place. This API is not exposed as an MCP tool.

## Working copies versus immutable objects

Every graph has a revision derived from indexed input bytes and settings. `status.provenance` separately records origin. A regular `index`/`sync` reads working files; `observedClean` means Git status was clean immediately before and after the scan, **not** that graph content is an atomic Git checkout. Dirty is reported separately. Unknown, unsupported worktrees, unborn HEAD, or configured Git filters do not manufacture a clean result. Ignored files/submodule changes are outside the observation. No remote URL, usernames, filename list, or absolute checkout path is written to the provenance record. If provenance was unavailable or a crash occurs between graph and revision-guarded metadata writes, readers see unavailable/missing provenance, never metadata from an older revision.

For a reproducible source snapshot, use a local object:

```sh
codeweave --db /absolute/graph.sqlite --repo billing index-commit /absolute/checkout \
  --commit "$(git -C /absolute/checkout rev-parse HEAD)" --store-source
```

Only full 40-/64-character **commit** OIDs (not branches/tags/blob OIDs) are accepted. Bytes come from local Git objects through read-only plumbing, not checkout files. Regular files only; symlinks/submodules excluded, UTF-8 paths, bounded listing, at most 200,000 entries/512 MiB extracted into a private temporary directory. No hooks, remote fetching, Git LFS/smudge filters, or unpinned external SCIP inputs. `immutable:true` applies to this input tree, not to the forever-latest DB: a later explicit sync can replace it.

## WAL recovery

After validation, a **writable** open on Linux/macOS checks the size of the owned SQLite WAL. If it exceeds 64 MiB (override: `SPANNERCG_WAL_HEAL_MB`), Codeweave runs a passive checkpoint and tries a SQLite truncate checkpoint only after full backfill. It does not delete journal files. A pinned reader or another writer can prevent reclamation; a subsequent writable open can retry. Explicit library checkpoint calls use the same validated connection, do not busy-wait for competing readers, and restore the connection's ordinary busy timeout. Backfilling pages still involves synchronous filesystem I/O.

Read-only MCP and CLI requests do not start recovery, migrate or checkpoint on close. A read-only reopen is not a request to clean up WAL space. Normal small databases can leave a WAL on disk. A successful size decrease is an observation, not exclusive ownership of all concurrent DB activity. Changing archive names or substituting files under a running process is unsupported; visible identity changes cause maintenance to abstain. Atomic publication remains one transaction, **not** an upstream multi-batch deferral valve.
