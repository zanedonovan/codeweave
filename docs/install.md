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

A pushed version tag must match the CLI package version. Tags and manual validation produce CI artifacts, not public releases. The verification job requires **exactly one archive per target**, verifies its checksum and inspects the Mach-O/ELF architecture inside it. A checksum is an integrity check, not a publisher signature. Only a separate, explicit manual run on a matching tag with `stage_draft` enabled can create a **draft** release. No job publishes or overwrites a release. Before making a release public, require the requested parity, coverage, mutation and native acceptance gates, and review redistributed dependency notices. When publishing is approved and the release is public, download its four archives and the original `SHA256SUMS` to an empty directory, and run `python3 packaging/release.py formula vX.Y.Z DIRECTORY > /tmp/codeweave.rb` to reverify the actual bytes and generate the stable formula for review. Do not copy it into the tap until those exact URLs exist and macOS/Linux installs pass. Never publish placeholder checksums.

Maintainers can opt into native-only QA by pushing the exact reviewed commit to a branch matching `qa/native-*` (for example `qa/native-baf1569`). Ordinary `main` pushes do not run this matrix. A QA push has repository-read permissions; it runs the same native binary and HEAD formula jobs plus archive verification, **not** release creation. The workflow checks both host architecture and source SHA, and exercises the matching plugin's advertised stdio command against each installed binary without a login or model call. Inspect the Actions run for that SHA: an upload is not a passing receipt for unfinished Brew jobs. A newer push to the same QA branch cancels a stale run. Tags are unnecessary for QA.

On a manual run, `strict_acceptance` measures the exact candidate without creating a release. Every manual draft requires all of these gates:
- The four native archive checks and four native HEAD formula install/test jobs.
- Fresh workspace LLVM evidence, both first-party and reference-derived Rust, at exactly 100% measured lines and branch outcomes. Uninstrumented production files fail closed except for the exact hashes of two reviewed declaration-only files; they are not counted as covered.
- All [81 pinned reference fixtures](../verification/quality/run_reference.py) run against the exact Linux x86_64 executable extracted from the verified archives. A deliberate decision not to reproduce a questionable reference edge is still a failure of **exact reference inclusion**, not evidence of an unsafe port. Passing this subset cannot establish total feature parity.
- All [19 selected workspace faults](../verification/quality/mutate.py) and [3 adapter faults](../verification/mcp/mutate.py) must fail their previously passing tests on this revision. A timeout, build error, missing fault or stale report cannot pass. This does not measure all possible mutations.

A local [Linux verification receipt](../verification/clients/linux-brew-01faf02.json) records the current distinction: Homebrew fetched the exact commit, but the restricted host denied its required Unix socket before the formula built. A separate clean Cargo installation passed the real MCP bridge test. Neither is a passing Homebrew smoke test. These CI jobs have not been run as part of this verification.

The binary-backed stable formula still needs actual install and smoke tests against the published assets on each supported platform. A syntax-valid generated formula or a passing HEAD build does not verify stable installation.
