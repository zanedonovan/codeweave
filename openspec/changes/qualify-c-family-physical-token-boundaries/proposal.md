## Why

C-family preprocessing repairs have finite physical-line and lexical-token boundaries. Simple repeated-line tests do not prove that comments, mixed line endings, Unicode, escaped strings and actual following declarations survive their composition with the raw visitor.

## What Changes

- Add exact table-driven controls to the existing native preparse test binary.
- Observe physical guard limits, nested and continued forms, raw delimiter bounds, and literal/comment/annotation composition with original UTF-16 graph locations.
- Preserve unsupported cases and document the distinct continued-macro-directive limitation rather than masking it as an accepted result.

## Impact

Verification only. No production changes, derivation revision, source-selection differences, new original parity credit or preprocessing/compiler claim.
