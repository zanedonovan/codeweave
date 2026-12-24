# Local owner-daemon control and staged-name integrity

Two independently reviewed changes:

- `enable-bound-daemon-owner-control` adds explicit named owner status and
  generation-bound cooperative stop on Unix. The reader token is not stop
  authority. `controls.py` exercises real disposable process, archive and
  control-directory fixtures, not a mock registry.
- `guard-git-hook-staged-name` closes a discovered prepared-file substitution
  bug in the existing local Git hook editor. The original managed hook feature
  and its historical raw outcomes remain separate. The new daemon editor has
  the equivalent held-file guard. `mutate.py` tests the selected guard
  omissions by compiling the exact production file-edit modules against the
  group's locked native dependencies, without modifying ordinary Cargo targets.

## Original scope

Pinned SpannerCG `0be8aa41994daa80a3f2262bed4c6ff12dc4494b`:
`daemon-registry.test.ts` declarations 59, 68, 72, 83, 97, 105 (16 static
`expect` sites). Their arbitrary caller-supplied Node PID/root registry contract
is **reference-only**; no native raw pair is claimed. All six unchanged bodies
passed, with 22 observed assertion calls. `daemon-bind-failure.test.ts:40`
(four static sites) is separately selected but was not executed: the observed
host denied an AF_UNIX stream socket constructor with errno 1. A failure
under that denied environment is not proof of the original directory collision
or lockfile cleanup. No additional paired raw denominator is added here.
The authentic native occupied TCP endpoint negative belongs to the separate
process driver, not a fabricated old Unix socket API.

The native grouped preflight actually passed all seven tests in the new
control module and the new prior Git hook substitution test (the full CLI
library group was 92/92). The older .71 results are not retroactively changed.

## Repeat

Use the exact copied candidate CLI and pinned local upstream checkout. These
programs create temporary fixture directories/children only; no real user
checkout, configuration, hook installation or daemon stop is performed.

```sh
python verification/daemon_control29/reference.py --upstream /path/to/pinned/reference --out /tmp/reference.json
python verification/daemon_control29/controls.py --cli /path/to/copied/codeweave --out /tmp/controls.json
python verification/git_hooks28/controls.py --cli /path/to/copied/codeweave --out /tmp/hooks.json
```

A local TCP permission failure, timeout, invalid setup or compile error is a
real failure/blocker, not a passed case. The selected guard-mutation runner
requires the actual revision and unique matching group artifacts; results are
not a claim of exhaustive mutation testing or arbitrary hostile same-user
filesystem security.

## Actual copied owner preflight

CLI SHA-256 `91a511bfc9f3da5a40b961e15f83e06efd7eab7a398084d57de63aeb50e7e634`
(pre-epoch, independent final replay remains separate):

- 14/14 live owner-daemon controls: actual occupied TCP endpoint, two
  independently controlled daemons, one-shot writer, read token isolation,
  in-flight SQLite fault/stop wait with old and fresh reads unchanged, repair
  compared to a new full index, crash/stale generation and directory replacement.
- 11/11 existing live Git event controls, and repeated original Git bodies
  7/7 reference, 4/7 native (the same three literal command/marker differences
  at original frames 61, 75, 87; 33/22 observed matcher calls). No extra
  original paired-site credit.
- Both named staged-file native baselines pass and all four selected compiling
  guard omission faults fail their exact native tests. Source, lockfile, compiler
  and selected group artifact digests are recorded in `mutations-preflight.json`.

The observed original AF_UNIX constructor denial is separate from the successful
actual TCP controls. No unsupported network environment or fake PID registry
claim is included in the live or mutation totals.

## Exact final copied runtime

Product `e2cf557dcf2d0150566a8be2619dbb8f55f529e0`, tree
`381e8aeebd59220ba57ee89f9147da13de902611`, CLI SHA-256
`20bb5f14538184c9766c75d3d4d2113dd03fa854883975f08f3361d5372579a5`.
The final actual replay again passes 14/14 owner-daemon controls and 11/11
existing Git controls; the seven unchanged original Git bodies produce the
same 7/7 reference and 4/7 native result (same source frames and assertion
counts). The six original-only registry bodies also replay byte-identically;
the conditional AF_UNIX bind body remains unattempted. No new paired original
site is credited. `final-binding.json` binds those four actual receipts and
checks that the earlier selected mutation source modules, Cargo.lock, mutator
and five direct dependency-artifact digests are unchanged. This carries the
previous four compiled kills forward on the unchanged exact subjects; it does
not claim a second mutation compilation.
