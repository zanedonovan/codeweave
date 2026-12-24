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

### Automatic watcher scope and hard links

A directory watch may miss a write through another hard link to an indexed
source. Before a candidate named watcher publication, and again before
committing it, inspect nofollow metadata for previously published ordinary
JS/TS names outside the selected event set. The check is relative to the held
checkout, not a search for aliases. A sampled multiply-linked regular file or
absent prior name requires a normal full reconciliation. Each sample is
limited to 16,384 names, 4 MiB of name bytes and 65,536 path components;
exceeding a limit also requires full reconciliation, which can cost more than
a selected edit. An unsafe or unreadable component observed within the budget
is an error, not authorization for additional source reads. Linked config,
retained source and checkout authority rules do not change.

The guard does not follow symlinks or read unselected source bodies. Explicit
manual `sync --path` still limits publication to the selected source. A link
created or removed after the samples, an outside-name write with no delivered
event, and concurrent checkout edits can remain unobserved. Neither a
successful selective batch nor its metadata samples prove freshness. Periodic
or explicit full reconciliation remains necessary.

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

## Optional local Git event refresh

When a persistent watcher is not suitable, install explicitly selected hooks in
an already indexed, directly owned local Git checkout. Use canonical absolute
paths and the exact published repository ID.

```sh
codeweave --db /absolute/index.sqlite3 --repo my-repo \
  git-hooks /absolute/project --action install
codeweave --db /absolute/index.sqlite3 --repo my-repo \
  git-hooks /absolute/project --action install --apply
codeweave git-hooks /absolute/project --action status
codeweave --db /absolute/index.sqlite3 --repo my-repo \
  git-hooks /absolute/project --action remove --apply
```

The first invocation previews without editing. Installation is never implicit.
Select hooks with repeatable `--hook post-commit|post-merge|post-checkout`
(all three by default). Specify the refresh profile on installation
(`--exclude RULE` repeatable, optional `--store-source`); earlier one-off
options are not inferred. Without `--store-source`, future full refreshes use
the normal nonretained-source profile. Compiler-overlay snapshots still require
an explicit overlay-bearing sync. Project policy is applied by the normal bounded
scanner. Changing the installed profile requires explicit removal and reinstallation.

Linux/macOS support directly owned, ordinary format-0 Git roots, with existing
`.git/hooks` or repository-local `.husky` directories; no shared worktree admin,
Git pointer, includes, alternate/ambiguous path, linked or group/other-writable
hook/config. Global and command-specific Git overrides are not inspected, so
status reports recognized **local** installation, not that Git will execute it.
Only a supported executable `#!/bin/sh` user hook can be shared. The exact
managed prefix runs in an isolated subshell before the original suffix; original
bytes and mode are retained. The installer will not replace modified/foreign
markers. Removal deletes only its exact created-only hook or restores the
preexisting bytes, including if the old archive is missing. The private
cooperation lock is kept inside `.git`. A multi-file apply checks all selections
first, uses per-file atomic changes, and can report partial application; it is
not an all-files filesystem transaction or a guarantee against arbitrary
noncooperating same-user editor races.

Each actual Git event attempts one synchronous local refresh; Git may wait for
that refresh. The managed command uses the recorded executable path and an
isolated environment, the checked checkout and physical archive identity, a
published checkout binding and the existing cooperating writer lease. There is
no implicit database creation or migration, external service, background
retry, SCM object/alternate-store traversal or promise of freshness. Replacing
the archive or moving/rebinding the checkout requires explicit reinstallation.
The local owner remains responsible for the executable at its recorded path
(including same-path upgrades). Missing executable, stale binding, busy writer
or failed publication emits a fixed warning and does not skip the preexisting
user hook; use an authorized explicit sync after resolving the issue.

## Explicit local owner control (Linux/macOS)

If you need to inspect or stop a particular foreground daemon without knowing its
PID, select an **existing**, canonical absolute private directory (owned by the
current effective user, mode `0700`). Keep it outside and disjoint from the
checkout and the archive/token paths; the archive/token parents must already
exist at their canonical paths. Each supervised daemon has its own directory.
Codeweave neither scans a registry nor creates this directory automatically.

```sh
mkdir -m 700 /absolute/private-control
codeweave --db /absolute/graph.sqlite --repo billing daemon /absolute/checkout \
  --listen 127.0.0.1:7317 --token-file /absolute/token \
  --control-dir /absolute/private-control
codeweave daemon-status --control-dir /absolute/private-control
# Use the exact runId just returned by daemon-status.
codeweave daemon-stop --control-dir /absolute/private-control \
  --run-id CURRENT_RUN_ID --yes --wait-secs 10
```

Status is a local read-only observation of the held supervisor and generation
locks and a matching readiness ticket, not a query to the graph archive. It
reports `ready`, `stopRequested`, `draining`, `transitioning`, or `inactive`.
A transitioning or invalid record is not proof of an active run. Stop requests
are bound to that exact generation, not a PID, and are never sent through HTTP
or MCP. A zero wait submits the request without waiting for drain;
`confirmed:false` is **not** confirmation that the daemon stopped. The current
publication finishes or fails atomically; the service shuts down and releases
its locks after its runtime's blocking workers have finished. Separate daemon
control directories are not an authorization to bypass the archive writer lease.
A one-shot writer remains a one-shot writer.

A successful listener bind precedes writer and owner-control initialization.
The ready ticket is published only after the watcher and read pool have been
prepared. If the process crashes, the operating system releases its locks; a
restart obtains a new generation and does not inherit the previous stop intent.
Keep the recognized lock/control files in place. Replacing the directory or
its required records revokes the observed run, rather than retargeting its
requests. This is a cooperative same-owner local facility, not protection
against a hostile process with the same account privileges or a substitute
for an OS supervisor. Checked file edits preserve substituted unrelated stage
names; the final check-to-system-call race against a noncooperating same-owner
editor is not a filesystem-wide transaction. No arbitrary PID signal, global
process discovery, service installation, or bearer-token stop permission is
provided. `--queue-reads` is independently opt-in for bounded read admission;
it does not grant owner control.

## Native watcher subscription recovery

The native notification subscription and SQLite publication retry are separate.
A kernel/backend rescan indication schedules a full reconciliation; a reported
backend error additionally invalidates the current subscription's observation
coverage. The supervisor retires that one backend and tries a registration of
the same held checkout with bounded backoff (one second, doubling to at most
30 seconds). While coverage is uncertain, full reconciliation continues at no
more than the shorter of the configured periodic interval and 30 seconds,
subject to the existing publication/backoff and synchronous I/O limits. A
successful full scan while the backend is retired does not restore notification
coverage. The replacement backend must register and complete its own fenced
full reconciliation. Old callback generations cannot operate on that new
subscription. A changed visible checkout or archive authority during recovery
is refused; verify it and restart explicitly.

The watched repository's existing bounded MCP observation receipt includes
`subscriptionState` (`untracked`, `starting`, `recovering`, `polling`,
`reconciling`, `subscribed`) and `subscriptionRetryPending`. Existing `degraded`
and `retryPending` continue to describe publication failures/backoff, not
notification coverage. `subscribed` means this process registered its current
backend and completed that generation's full reconciliation. It is not proof
that the OS delivered every event or that the immutable graph matches current
working files. A backend can fail to observe changes without a reported error;
periodic reconciliation is still necessary. No new MCP tool, repository grant,
source bytes, local paths, or raw backend error data is included. Startup still
requires actual registration; owner generation readiness and stop/drain
behavior are unchanged.
