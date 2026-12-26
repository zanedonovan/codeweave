## Why

The pinned C grammar represents the compiler-valid callback array initializer `(Ptr)&right` as a binary expression, despite the prior ordinary pointer typedef and same-unit static function definition. The exact old C fixture retains the raw call and existing left handler but omits the right handler.

## What changes

Certify only this exact C grammar ambiguity in a bounded static positional callback array, with a unique preceding pointer typedef and matching ordinary primitive static provider signature. Preserve the existing raw extractor, ordinary slots, C++ profile and compiler precedence.
