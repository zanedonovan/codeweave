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

## From a checkout

```sh
cargo install --locked --path crates/cli
```

You need Rust, a C/C++ toolchain and CMake available during the build. No Google account or external service is needed to run it.

## Release maintenance

[Native release candidates](../.github/workflows/release-candidates.yml) builds on the four matching [GitHub-hosted runners](https://docs.github.com/en/actions/reference/runners/github-hosted-runners): macOS 15 arm64 and Intel, Ubuntu 24.04 arm64 and x86_64. Each runner checks its native target, runs the workspace tests and tests the actual release binary with the real stdio/HTTP bridge. A separate four-platform CI job installs and tests the HEAD formula using a local Git mirror fixed at the candidate commit, not a moving branch. The Linux artifacts target glibc on the build platform; they are not static musl builds. macOS binaries are not claimed signed or notarized. The compressed native downloads contain `codeweave`; the source formula installs both executable names.

A pushed version tag must match the CLI package version. Tags and manual validation produce CI artifacts, not public releases. The verification job requires **exactly one archive per target**, verifies its checksum and inspects the Mach-O/ELF architecture inside it. A checksum is an integrity check, not a publisher signature. Only a separate, explicit manual run on a matching tag with `stage_draft` enabled can create a **draft** release. No job publishes or overwrites a release. Before making a release public, require the requested parity, coverage, mutation and native acceptance gates, and review redistributed dependency notices. When publishing is approved and the release is public, download its four archives to an empty directory, split the published SHA256SUMS into the four per-asset `.sha256` files, and run `python3 packaging/release.py formula vX.Y.Z DIRECTORY > /tmp/codeweave.rb` to reverify the actual bytes and generate the stable formula for review. Do not copy it into the tap until those exact URLs exist and macOS/Linux installs pass. Never publish placeholder checksums.
