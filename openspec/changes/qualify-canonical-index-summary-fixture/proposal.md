## Why

After the PHP case-spelling fixture correction, both native macOS jobs passed that fixture but failed the CLI index summary identity test during initial indexing. It called the internal index lifecycle with an uncanonicalized temporary checkout, bypassing the canonicalization used by the public command.

## What Changes

Use the production root-selection boundary for the fixture and demonstrate a symlinked ancestor even on Linux. Preserve the archive replacement and original writer identity assertions. No production code change or release waiver.
