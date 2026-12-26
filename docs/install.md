# Install Codeweave

## Homebrew (macOS and Linux)

This project is its own [third-party tap](https://docs.brew.sh/Taps), **not** a Homebrew/core formula.

```sh
brew tap zanedonovan/codeweave https://github.com/zanedonovan/codeweave
# On current Homebrew, review the formula and trust it specifically (not the whole tap).
brew trust --formula zanedonovan/codeweave/codeweave
brew install --HEAD zanedonovan/codeweave/codeweave
brew test --HEAD zanedonovan/codeweave/codeweave
codeweave --version
```

The initial formula builds the current development branch; it is not a stable release or a prebuilt bottle. The [Homebrew Rust build](https://docs.brew.sh/Language-Specific-Formulae#rust) fetches locked dependencies before an offline compile. It installs both `codeweave` and the compatibility executable `spannercg`. Upgrading HEAD requires `brew upgrade --fetch-HEAD zanedonovan/codeweave/codeweave`.

## Matching client plugins and service templates

New HEAD installs and, once separately promoted, matching new-format stable installs include the inert client plugin, Codex marketplace descriptor, service examples, and client instructions from the same staged source commit. Locate the installed asset root without guessing the keg version:

```sh
assets="$(brew --prefix zanedonovan/codeweave/codeweave)/share/codeweave"
cat "$assets/packaging/client-assets.txt"
```

The assets remain inert until you choose to use them. The marketplace root is `$assets` (the hidden `.agents/plugins/marketplace.json` points to `./plugin`), the Antigravity plugin is `$assets/plugin`, the Pi package is `$assets/plugin/pi`, the examples are `$assets/docs/service/`, and instructions are `$assets/docs/clients.md`. The bundled client instructions are not a complete offline documentation site; links to other source or vendor documentation may require the matching checkout or network access. Use the host client's explicit install/remove operation, and review and edit service templates before selecting your OS supervisor. Homebrew does not configure a client, install a vendor plugin, register a marketplace, or start a service automatically. Updating the keg does not reload an already installed vendor plugin cache.

New standalone native candidate archives include the same 16 matching inert files at the archive root, alongside `codeweave`, `LICENSE` and notices. After verifying the candidate checksum through the matching source tools, unpack into a fresh directory; use that directory as `$assets` so its `plugin/`, `.agents/`, and `docs/service/` layout matches the instructions above. Earlier HEAD installs and earlier archive formats lacked these assets. Use the matching source revision if the archive or installed keg lacks the manifest. Do not mix today's branch tip with an older binary.

For a **published stable release**, substitute the exact tag of your archive (do not use this command to infer a stable release exists):

```sh
tag=vX.Y.Z
git clone --depth 1 --branch "$tag" https://github.com/zanedonovan/codeweave.git codeweave-src
git -C codeweave-src rev-parse HEAD
```

For a **development Homebrew HEAD install** as above, use the source commit in the installed HEAD keg name, not today's possibly newer branch tip. This fails rather than guessing if the keg name doesn't contain a commit:

```sh
(
  set -eu
  keg=$(cd "$(brew --prefix zanedonovan/codeweave/codeweave)" && pwd -P)
  version=$(basename "$keg")
  case "$version" in HEAD-*) rev=${version#HEAD-} ;; *) echo "not an identifiable HEAD keg" >&2; exit 1 ;; esac
  case "$rev" in ''|*[!0-9a-fA-F]*) echo "unrecognized HEAD commit" >&2; exit 1 ;; esac
  git clone --no-checkout https://github.com/zanedonovan/codeweave.git codeweave-src
  commit=$(git -C codeweave-src rev-parse --verify "${rev}^{commit}")
  git -C codeweave-src checkout --detach "$commit"
)
```

Use `codeweave-src/plugin/` and `codeweave-src/docs/service/`. If your package manager does not expose a source commit, use a checkout pinned to a known commit and build the binary from that same checkout; a matching package-version string alone cannot identify a HEAD build.

## From a checkout

```sh
cargo install --locked --path crates/cli
```

You need Rust, a C/C++ toolchain and CMake available during the build. No Google account or external service is needed to run it.

## Release maintenance

[Native release candidates](../.github/workflows/release-candidates.yml) builds on the four matching [GitHub-hosted runners](https://docs.github.com/en/actions/reference/runners/github-hosted-runners): macOS 15 arm64 and Intel, Ubuntu 24.04 arm64 and x86_64. Each runner checks its native target, runs the workspace tests and tests the actual release binary with the real stdio/HTTP bridge. A separate four-platform CI job installs and tests the HEAD formula using a local Git mirror fixed at the candidate commit, not a moving branch. The Linux artifacts target glibc on the build platform; they are not static musl builds. The runner labels do **not** establish minimum supported macOS or glibc versions. Check each release's published artifact: inspect Mach-O deployment target with `vtool -show-build` (or `otool -l`) and ELF interpreter/GLIBC symbol requirements with `readelf -l --version-info`; confirm by actually running on the oldest OS being claimed. macOS binaries are not claimed signed or notarized. New native candidate archives contain `codeweave` and the explicitly enumerated client/service assets alongside notices; the HEAD source formula installs both executable names and the matching assets. The native jobs validate and safely stage the packaged archive, then exercise the actual unpacked binary and plugin configuration; the HEAD jobs separately check installed file names and bytes and smoke the installed plugin. Archive members must match the fixed source assets and grammar notices plus the Cargo notice inventory, with canonical unique relative names, ordinary files, fixed tar metadata and bounded member sizes. The physical USTAR stream is validated before logical tar parsing, including refusal of extended headers and hidden trailing records. Cargo notice verification checks the producer’s declared internal inventory, not independent dependency completeness or per-notice digests; the existing outer checksum and release identity checks remain separate. Use the verification code from the matching source revision for an older archive format.

A pushed version tag must match the CLI package version. Tags and manual validation produce CI artifacts, not public releases. Verification requires exactly one archive per target and checks the SHA256 manifest, each Mach-O/ELF architecture, strict internal member inventory, and the same-source asset bytes in every archive. Checksums prove consistency, not publisher identity. A maintainer can explicitly select a matching tag with `stage_draft`: only after all strict gates pass can this create a **draft**. No job publishes or overwrites a GitHub release.

### On-demand native QA: same SHA, different scope

Only explicit QA branches, tags and manual invocations start this workflow. On an ordinary `main` push none of these jobs run. A maintainer can push the reviewed commit to one of these branch names:

| Branch | Real jobs that run | Not established by this lane |
|---|---|---|
| `qa/native-<id>` | Four native workspace/release binaries, four genuine Homebrew HEAD installs and tests, cross-archive verification | Strict release acceptance |
| `qa/binaries-<id>` (except the packaged Brew subprefix below) | The four native workspace/release binaries and archive verification | Any Homebrew installation |
| `qa/binaries-brew-<id>` | The four native binaries and archive verification, then four real packaged-candidate Brew installs from private local verified artifact URLs | HEAD source builds, actual published stable URLs, or strict release acceptance |
| `qa/head-brew-<id>` | The four HEAD formula installs, revision checks, formula and transport tests | Native workspace/archived release qualification |
| `qa/coverage-<id>` | Workspace LLVM measurement and exact 100% line/branch gate on one Linux runner; measured JSON is retained even when the gate is red | Native archive, Homebrew, parity, mutation or release qualification |
| `qa/reference-<id>` | Four native workspace/release binaries, archive verification, raw and source-truth reference checks, whole-body replay and full-local inventory; failed evidence remains visible | Homebrew, 100% coverage, top-level mutation or release qualification |

Use a scoped lane to retest the changed layer, not to combine unrelated historical passes. The push uses read-only repository permission, unmodified `brew install --HEAD` dependency resolution, standard [GitHub-hosted runners](https://docs.github.com/en/actions/reference/runners/github-hosted-runners) and a local source mirror fixed to the checked-out SHA. A newer push to the **same** QA branch supersedes its older run. No QA branch can stage a release. The coverage-only route reports `candidate-workspace-coverage` for the checked-out SHA; an absent report is not a completed measurement, and uncovered counters do not pass the gate. A valid tagged manual draft requires successful complete native and HEAD matrices **within that qualifying run**, as well as the other strict gates. The reference route keeps the same four-host archive checks and pinned reference gates as a strict run. Retrieve `candidate-exact-reference`, `candidate-original-body-evidence-<attempt>` and `candidate-full-local-parity-<attempt>` from that exact run even when a gate reports a mismatch. A failed or missing report does not count as a pass; the full-local inventory is deliberately non-success while recognized scenarios remain unqualified. The separate coverage, Homebrew and top-level mutation jobs are not run on this push route.

The packaged-candidate diagnostic uses the exact same-attempt complete four-archive set, generated stable formula (only its four release URLs changed to private local artifact URLs), standard Brew install/test on the native host, and actual installed binary/asset/notice and HTTP/stdio checks. It does not rebuild Rust/CMake in the consumer or skip dependencies. If local URL transport or exact installed-member verification refuses, that host remains non-passing. This is separate from the HEAD matrix and the post-publication stable URL matrix; a passing candidate job cannot replace either mandatory gate. No packaged candidate formula is published by this route.

The Intel macOS HEAD job gets 240 minutes; the other HEAD jobs get 90. [Homebrew chooses a matching compatible bottle when available](https://docs.brew.sh/Bottles). [Its support policy](https://docs.brew.sh/Support-Tiers) classifies Intel macOS as Tier 3; do not assume a bottle exists for every compiler dependency. The job reports `brew config` and available Rust/CMake bottles, uses the runner's default prefix, resolves its dependencies normally, and runs its formula and MCP tests **after** the install. A timeout is a non-pass, even if a dependency spent hours compiling. This budget is below GitHub's [hosted job limit](https://docs.github.com/en/actions/reference/limits); it is not a guarantee of success. Stable post-publication testing remains a separate four-host matrix against the actual released archive URLs.

[Historical run 51054293169](https://github.com/zanedonovan/codeweave/actions/runs/51054293169), SHA `848e5dc`: both Linux HEAD installs and macOS arm64 HEAD passed. Intel HEAD was cancelled after the dependency build reached the old timeout; neither macOS native workspace job passed. The two Linux native jobs passed. The run did **not** qualify the four platforms. A local fix or later source change is not a hosted retest of that SHA.

On a manual run, `strict_acceptance` measures the exact candidate without creating a release. Every manual draft requires all of these gates:
- The four native archive checks and four native HEAD formula install/test jobs.
- Fresh workspace LLVM evidence, both first-party and reference-derived Rust, at exactly 100% measured lines and branch outcomes. Uninstrumented production files fail closed except for two exact reviewed declaration-only files and the unchanged daemon fallback inactive on the explicitly measured supported Unix target. These remain unmeasured, not covered; no Windows fallback execution is claimed. The same instrumented CLI must also pass the confined Git-hook, client-refresh and owner-daemon controls with actual direct profile evidence.
- The unchanged [raw inclusion check](../verification/quality/check_reference.py) reports its own **PASS/FAIL** and exit code on all 81 pinned fixtures. The separate [source-truth gate](../verification/quality/run_source_truth.py) decides release acceptance: it requires every other original relationship, all 81 successful indexes, and six independently rerun original/repaired graph and public CLI controls. The original three exact source-bound omissions (MediatR controller Notify calls Publish on ISender, Vuex missing registration, Celery unknown app) remain independently checked. Five [additional exact relationships](../verification/quality/semantic/README.md) and twelve [typed navigation / original source controls](../verification/quality/semantic/navigation.md) require complete pinned reference sets and both graph and public-navigation controls on literal and changed source. Fixture hashes, endpoint paths/kinds/names/rows, source evidence and decision are fixed. A new omission in the same project, reproducing a forbidden edge, or losing a repaired edge fails; no raw result is relabelled. This is not a full framework-runtime simulation or total parity.
- A separate [335 unchanged body gate](../verification/quality/body-gate/README.md) runs 14 file-selection, five graph and all 70 selected resolution bodies against the actual archived Linux CLI; 130 + 116 extraction bodies use the independently built, same-revision library probe. Raw resolution outcomes stay visible even when the narrowly specified C#/Go assertions satisfy all compilation, corrected-body, graph and public-navigation controls. Another unproven failure blocks the draft. This gate is independent of the 81 fixture projects.
- On [Codeweave's pinned public source](https://github.com/zanedonovan/codeweave/tree/f8a0bbff584dd5c055d02b44dff6852efa7d3f27), [two-engine E2E](../verification/quality/public_sync.py) checks matching named declarations through CLI and real stdio MCP. It renames one actual function and its call site in temporary copies, verifies old/new symbols, checks an unchanged symbol on a different file, and compares each engine's incremental graph against an independent fresh index (file hashes, nodes and typed edges with multiplicities). Both engines must pass; a shared limitation is not success. No published source is edited.
- The packaged Linux executable must pass all eight pinned original CLI cases in the explicit local `-p` profile. The native JSON profile is measured separately for comparison, not expected to match original display formats. Strict public graph validation re-indexes the entire pinned public project and its unchanged core subtree with both engines and checks their actual CLI results, positively and negatively grounded Rust edges, and impact on the real integration test. This is required **in addition to** the existing CLI/MCP edit–sync–fresh test; passing one cannot excuse failure of another.
- All [19 selected workspace faults](../verification/quality/mutate.py) and [3 adapter faults](../verification/mcp/mutate.py) must fail their previously passing tests on this revision. A timeout, build error, missing fault or stale report cannot pass. The three [checkout authority mutations](../verification/quality/mutate_checkout.py) must also compile and be killed in their isolated production-module harness. This does not measure all possible mutations.

A local [Linux verification receipt](../verification/clients/linux-brew-01faf02.json) records the current distinction: Homebrew fetched the exact commit, but the restricted host denied its required Unix socket before the formula built. A separate clean Cargo installation passed the real MCP bridge test. Neither local operation is a passing Homebrew smoke test. See the separate historical hosted results above; later candidate and stable statuses must be checked on their own SHA.

### Published stable release → Homebrew

**Packaging support is not stable release qualification.** New generated stable formulas now install the exact verified matching archive assets, in the same inert shared-data layout as HEAD. This does not publish a release or establish native stable acceptance. Earlier tagged checkouts retain their pinned source and earlier archive verification behavior.

Once a maintainer separately **publishes** that validated GitHub draft, the [stable tap workflow](../.github/workflows/promote-brew.yml) runs automatically. It does not create releases or tags and does not update Homebrew/core.

1. Keep the `Codeweave-Candidate:` line in the release notes. The workflow checks the exact tag/commit, the successful strict run and its checksum artifact, the five actual GitHub release assets, their digests, and the archive architectures. A prerelease, manually assembled release without verified evidence, expired evidence or mismatched bytes does not update the tap. Publish from a human/authorized release identity: GitHub normally suppresses new workflow runs for events created with the repository's `GITHUB_TOKEN`.
2. macOS arm64/Intel and Linux arm64/x86_64 install the generated stable formula from temporary taps using the **published** URLs. Each must pass `brew test`, both executable names, the real HTTP/stdio bridge, exact same-source installed asset bytes and notice inventory, and the installed plugin's stdio lookup. Cargo notice verification checks the producer’s internal notice path inventory, not independent dependency completeness or individual notice digests; the certified outer archive checksum remains mandatory.
3. Only then can one non-forced fast-forward commit update `Formula/codeweave.rb` in this repository. A moved default branch, changed release, failed host, version downgrade or branch protection that rejects the bot stops the update. Inspect the failed run and rerun after resolving the cause; do not force-push or bypass branch protection. The validated formula retains `brew install --HEAD` with head-only build dependencies.

After the promotion commit reaches the tap, stable users can run `brew update && brew install zanedonovan/codeweave/codeweave` without `--HEAD`. Until then the released binaries and the tap are separate states. This automation has not itself published or verified a stable release here.

Homebrew [fetches the active source/archive before staging](https://github.com/Homebrew/brew/blob/a0c65db78a9a8fdb84afa16e505c76196969d644/Library/Homebrew/formula.rb#L2045-L2052); its default [formula fetch hook is empty](https://github.com/Homebrew/brew/blob/a0c65db78a9a8fdb84afa16e505c76196969d644/Library/Homebrew/formula.rb#L1734-L1757). The stable hook therefore performs no Cargo operation; HEAD uses it for locked dependencies. The release identity recheck and Git update are separate operations: a subsequent asset replacement fails the pinned checksum at installation rather than validating different bytes. Expired artifacts, unexpected Actions API/job shapes or unavailable hosted runners block promotion. Local Git/Ruby tests do not establish that the GitHub-hosted run has succeeded.

**Stable release is blocked.** The 335-body gate and 81-project graph gate verify only their stated subsets. A separate mandatory `full-local-parity` candidate job inventories the exact upstream declaration scope and joins available fresh measurements from the same verified release member and workflow attempt. After the 335-body receipt is bound, the job independently executes 22 sync and 25 workspace bodies against that same archived CLI and pinned upstream. Their 47 distinct source declarations bring that bounded observation inventory to 382 when verified. A separate fresh replay then checks 19 navigation invocations from 13 further declarations, including seven parameter values from a single declaration. The maximum is 395 measured declarations, not 395 passes: raw failures remain failures and developer-machine replays never qualify the release archive. A full portable invocation/semantic comparator does not yet exist: this job emits the outstanding scope and returns nonzero. A past local report, green HEAD install, or a zero mocked remainder cannot authorize a draft or stable Brew promotion. The six provider-specific setup suites are not portable test passes; mixed/unknown cases cannot be excluded. Linux/macOS `brew --HEAD` diagnostics remain separate.

On a retried candidate run, rerun all four native producers. The verifier rejects a fourth archive from an earlier attempt even at the same commit; rerunning only a failed consumer may leave the current attempt incomplete.
