# Project policy: three full loader groups

`run.py` executes all 24 pinned Vitest bodies (34 static expectation sites) from the include, exclude and extension loaders. The native lane substitutes only the four loader calls, each reading the requested field from the real local `codeweave project-config ROOT` command. It does not repair malformed input, reimplement patterns in JavaScript, or count cache behavior / process timing as a match. Pinned upstream SHA, suite bytes, adapter, runner, binary, exact source line and raw statuses are in the receipts.

```sh
python3 verification/project_policy/run.py --upstream ../upstream --cli target/debug/codeweave --out /tmp/loader.json
python3 verification/project_policy/controls.py --cli target/debug/codeweave --out /tmp/actual-policy.json
```

The previous development binary (**not** the final phase 19 release candidate) passed 3/24; its inspector did not even return the include and exclude fields. The new inspector and the scanner share a bounded parser. Pinned upstream passes 24/24; the native CLI passes 14/24. The 10 literal differences remain failures:

| Original suite | Failing source lines | What differs |
|---|---|---|
| include-config | 66, 71, 76 | Rust does not drop nonstrings, turn a wrong field type into no rules, or use defaults for malformed JSON. |
| exclude-config | 57, 62, 67 | Same three differences. Ordered gitignore strings retain their literal escapes and spaces. |
| extension-mapping | 81, 86, 91, 96 | An unsupported language, compound/invalid extension key, malformed document or nonobject mapping fails the whole operation rather than silently ignoring part or all of it. |

The separate Linux fixture uses real CLI processes and two SQLite readers: one pinned at the old graph; one observing published updates. Only configuration changes between two successful publications. A fresh third archive must produce the identical revision, selected file modes, content hashes, symbols and edge-site projection; no archive retains source. Unsafe regular-file aliases, dangling links, oversized or malformed settings and other unusable inputs leave both revisions unchanged. The test renames the checkout and requires an explicit new publication before reading changes under its new path. It neither exercises Windows runtime nor proves cross-process configuration caching.

## Optional selector contract correction

At `1d7cc11`, the previously authored Rust test `diagnostics_for_invalid_repo_configuration_leave_previous_graph` failed at line 123: it treated a symlinked config as if it were absent. The [historical failure](selector-historical-failure.json) binds the exact old assertion, source blob and suite log. It remains a failed test on that source revision. The correction changes tests and documentation only, not the product or the upstream parity count.

The new SDK regression checks both the path and held-directory selector, the valid no-ID and missing cases, a link to a real external config and a dangling link, an explicit-ID index failure, the exact old snapshot and recovery with a regular file. The [separate CLI replay](selector-contract-1d7cc11.json) runs on the unchanged frozen .62 executable. Its two live read-only SQLite connections see the previous graph throughout four unsuccessful full index attempts; the first remains pinned after repair. On Linux, an inotify watch on the external target inode has a real positive-read control and records zero subsequent open/access/modify events during the failed operations. This is measured in this fixture, not a platform-wide guarantee.

```sh
LLVM_PROFILE_FILE=/dev/null python3 verification/project_policy/selector_contract.py --cli target/debug/codeweave --out /tmp/selector.json
```

## Watcher controls with the current config contract

`watcher_contract.py` is a supplementary Linux test, not a replacement for the historical `watch_pending/control.py` or `watch_batches/controls.py` results. Both older scripts link their config to another pathname; the `.62` policy rejects that input. Its rejection does not establish whether the regular-config watcher still retries failed publications.

The [new observation](watcher-contract-94abbb4.json) separates two recoveries. A real SQLite writer denies publication of an observed source edit; after the writer rolls back **outside the checkout**, the existing watcher publishes the queued update. An independent inotify observer first sees the source close-write, then sees no checkout mutation through the successful retry. Separately, a malformed singly linked config puts this watcher into degraded state. Repairing that same file **inside the checkout** is an explicit new event; the same process recovers. A pinned SQLite reader still sees the initial revision while fresh readers see the recovered graph. A new archive with the hardlinked config is refused before publishing a repository. The one-hour reconciliation interval cannot explain either recovery inside the test deadlines.

```sh
python3 verification/project_policy/watcher_contract.py --cli target/debug/codeweave --out /tmp/regular-watch.json
```
