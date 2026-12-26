## Why

A physical `#ifdef __cplusplus` can be part of an unused object-like macro replacement after line splicing, rather than a real preprocessing directive. The current bounded C guard normalizer starts a guard on that token and masks an ordinary live declaration up to a later real `#endif`. Compiler-valid C and C++ source establishes the difference.

## What Changes

- Distinguish a real directive-start candidate from existing directive membership and a spliced physical line in the existing lexer.
- Use that evidence only for the existing C++-only guard collector; preserve the annotation masks, real standalone guards and compound/nested guard vetoes.
- Retain the live C declaration and its original raw and public call coordinates without evaluating defines or expanding macros.

## Impact

C-family guard normalization and graph derivation. No general C/C++ preprocessor, build inference, application execution or unchanged-original parity claim.
