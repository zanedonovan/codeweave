## Why

A Homebrew HEAD install currently builds the native executables but leaves compatible client plugin and service example files in a separate checkout. Matching by version alone is insufficient for HEAD builds.

## What Changes

- Install a reviewed exact set of repository-owned client and service assets from the staged HEAD source under the formula's shared data directory.
- Verify exact installed names and bytes against the candidate checkout before using the installed plugin configuration in the existing HEAD matrix.
- Keep activation, service startup, release archives, stable formula promotion and all acceptance gates separate.
