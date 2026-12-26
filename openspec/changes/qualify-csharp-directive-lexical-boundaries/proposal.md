## Why

The existing branch-neutral C# normalizer blanks physical directive-looking lines even inside comments and verbatim interpolated strings. Compiler-accepted source shows this can remove documentation and actual interpolation expression call sites from the persisted graph, not merely change whitespace.

## What Changes

- Retain the existing directive mask but exempt a matched hash only when the pinned C# grammar proves it belongs to complete literal/comment content.
- Preserve interpolation expression calls and comment text with original coordinates, while retaining genuine conditional directive handling, including directives inside interpolation code.
- Add compiler-witness and parser-only controls for the exact bounded lexical distinction, including incomplete proof and raw-string forms.

## Impact

C# preparse and graph derivation. No condition evaluation, compiler-grade type resolution, runtime execution, general C# language-version claim or unchanged-original parity credit.
