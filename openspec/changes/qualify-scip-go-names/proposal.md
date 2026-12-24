## Why

A Go compiler's definition role is not alone proof that a same-spelled
occurrence in a declaration body is the declaration identifier. An enclosing
span fallback can bind a misplaced definition to the wrong source token.

## What changes

Certify Go SCIP definitions only at a unique actual declaration identifier
in a clean source CST and compatible existing extracted graph row and
terminal descriptor kind. Keep complete original compiler identity. Preserve
the source-level invocation/Method-descriptor distinction and import roles,
and keep other languages and raw extraction unchanged. These controls do not
expand the original test-body denominator.
