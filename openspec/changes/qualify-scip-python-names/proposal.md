## Why

Python compiler definitions must denote a declaration, not a same-spelled
recursive call, string, or body span. Parenthesized callable invocation is
ordinary Python syntax, but a generic following-character test can miss it.

## What changes

Bind Python SCIP definitions only to a unique real named declaration identifier
and classify calls only from the actual invoked name in a clean Python CST.
Retain full raw compiler symbol identity and the existing import-role precedence.
Keep the fixed prior SCIP cohort and source-derived compiler controls distinct.
