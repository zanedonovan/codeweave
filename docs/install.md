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

The HEAD formula and native release archives install executables, **not** the [client plugin](../plugin/) or the [launchd/systemd examples](service/). A binary does not require either. If you want one, use the matching source revision and inspect it first; do not install plugins or start services merely by downloading a release.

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

[Native release candidates](../.github/workflows/release-candidates.yml) builds on the four matching [GitHub-hosted runners](https://docs.github.com/en/actions/reference/runners/github-hosted-runners): macOS 15 arm64 and Intel, Ubuntu 24.04 arm64 and x86_64. Each runner checks its native target, runs the workspace tests and tests the actual release binary with the real stdio/HTTP bridge. A separate four-platform CI job installs and tests the HEAD formula using a local Git mirror fixed at the candidate commit, not a moving branch. The Linux artifacts target glibc on the build platform; they are not static musl builds. The runner labels do **not** establish minimum supported macOS or glibc versions. Check each release's published artifact: inspect Mach-O deployment target with `vtool -show-build` (or `otool -l`) and ELF interpreter/GLIBC symbol requirements with `readelf -l --version-info`; confirm by actually running on the oldest OS being claimed. macOS binaries are not claimed signed or notarized. The compressed native downloads contain `codeweave`; the source formula installs both executable names.

A pushed version tag must match the CLI package version. Tags and manual validation produce CI artifacts, not public releases. Verification requires exactly one archive per target and checks the SHA256 manifest and each Mach-O/ELF architecture. Checksums prove consistency, not publisher identity. A maintainer can explicitly select a matching tag with `stage_draft`: only after all strict gates pass can this create a **draft**. No job publishes or overwrites a GitHub release.

Maintainers can opt into native-only QA by pushing the exact reviewed commit to a branch matching `qa/native-*` (for example `qa/native-baf1569`). Ordinary `main` pushes do not run this matrix. A QA push has repository-read permissions; it runs the same native binary and HEAD formula jobs plus archive verification, **not** release creation. The workflow checks both host architecture and source SHA, and exercises the matching plugin's advertised stdio command against each installed binary without a login or model call. Inspect the Actions run for that SHA: an upload is not a passing receipt for unfinished Brew jobs. A newer push to the same QA branch cancels a stale run. Tags are unnecessary for QA.

On a manual run, `strict_acceptance` measures the exact candidate without creating a release. Every manual draft requires all of these gates:
- The four native archive checks and four native HEAD formula install/test jobs.
- Fresh workspace LLVM evidence, both first-party and reference-derived Rust, at exactly 100% measured lines and branch outcomes. Uninstrumented production files fail closed except for the exact hashes of two reviewed declaration-only files; they are not counted as covered.
- The unchanged [raw inclusion check](../verification/quality/check_reference.py) reports its own **PASS/FAIL** and exit code on all 81 pinned fixtures. The separate [source-truth gate](../verification/quality/run_source_truth.py) decides release acceptance: it requires every other original relationship, all 81 successful indexes, and six independently rerun original/repaired graph and public CLI controls. The original three exact source-bound omissions (MediatR controller Notify calls Publish on ISender, Vuex missing registration, Celery unknown app) remain independently checked. Five [additional exact relationships](../verification/quality/semantic/README.md) require complete pinned reference sets and both graph and public-navigation controls on literal and changed source. Fixture hashes, endpoint paths/kinds/names/rows, source evidence and decision are fixed. A new omission in the same project, reproducing a forbidden edge, or losing a repaired edge fails; no raw result is relabelled. This is not a full framework-runtime simulation or total parity.
- On [Codeweave's pinned public source](https://github.com/zanedonovan/codeweave/tree/f8a0bbff584dd5c055d02b44dff6852efa7d3f27), [two-engine E2E](../verification/quality/public_sync.py) checks matching named declarations through CLI and real stdio MCP. It renames one actual function and its call site in temporary copies, verifies old/new symbols, checks an unchanged symbol on a different file, and compares each engine's incremental graph against an independent fresh index (file hashes, nodes and typed edges with multiplicities). Both engines must pass; a shared limitation is not success. No published source is edited.
- The packaged Linux executable must pass all eight pinned original CLI cases in the explicit local `-p` profile. The native JSON profile is measured separately for comparison, not expected to match original display formats. Strict public graph validation re-indexes the entire pinned public project and its unchanged core subtree with both engines and checks their actual CLI results, positively and negatively grounded Rust edges, and impact on the real integration test. This is required **in addition to** the existing CLI/MCP edit–sync–fresh test; passing one cannot excuse failure of another.
- All [19 selected workspace faults](../verification/quality/mutate.py) and [3 adapter faults](../verification/mcp/mutate.py) must fail their previously passing tests on this revision. A timeout, build error, missing fault or stale report cannot pass. The three [checkout authority mutations](../verification/quality/mutate_checkout.py) must also compile and be killed in their isolated production-module harness. This does not measure all possible mutations.

A local [Linux verification receipt](../verification/clients/linux-brew-01faf02.json) records the current distinction: Homebrew fetched the exact commit, but the restricted host denied its required Unix socket before the formula built. A separate clean Cargo installation passed the real MCP bridge test. Neither is a passing Homebrew smoke test. These CI jobs have not been run as part of this verification.

### Published stable release → Homebrew

Once a maintainer separately **publishes** that validated GitHub draft, the [stable tap workflow](../.github/workflows/promote-brew.yml) runs automatically. It does not create releases or tags and does not update Homebrew/core.

1. Keep the `Codeweave-Candidate:` line in the release notes. The workflow checks the exact tag/commit, the successful strict run and its checksum artifact, the five actual GitHub release assets, their digests, and the archive architectures. A prerelease, manually assembled release without verified evidence, expired evidence or mismatched bytes does not update the tap. Publish from a human/authorized release identity: GitHub normally suppresses new workflow runs for events created with the repository's `GITHUB_TOKEN`.
2. macOS arm64/Intel and Linux arm64/x86_64 install the generated stable formula from temporary taps using the **published** URLs. Each must pass `brew test`, both executable names, the real HTTP/stdio bridge, and the matching plugin's stdio lookup.
3. Only then can one non-forced fast-forward commit update `Formula/codeweave.rb` in this repository. A moved default branch, changed release, failed host, version downgrade or branch protection that rejects the bot stops the update. Inspect the failed run and rerun after resolving the cause; do not force-push or bypass branch protection. The validated formula retains `brew install --HEAD` with head-only build dependencies.

After the promotion commit reaches the tap, stable users can run `brew update && brew install zanedonovan/codeweave/codeweave` without `--HEAD`. Until then the released binaries and the tap are separate states. This automation has not itself published or verified a stable release here.

Homebrew [fetches the active source/archive before staging](https://github.com/Homebrew/brew/blob/a0c65db78a9a8fdb84afa16e505c76196969d644/Library/Homebrew/formula.rb#L2045-L2052); its default [formula fetch hook is empty](https://github.com/Homebrew/brew/blob/a0c65db78a9a8fdb84afa16e505c76196969d644/Library/Homebrew/formula.rb#L1734-L1757). The stable hook therefore performs no Cargo operation; HEAD uses it for locked dependencies. The release identity recheck and Git update are separate operations: a subsequent asset replacement fails the pinned checksum at installation rather than validating different bytes. Expired artifacts, unexpected Actions API/job shapes or unavailable hosted runners block promotion. Local Git/Ruby tests do not establish that the GitHub-hosted run has succeeded.
