## Why
Native C-family literal header navigation currently refuses any translation unit with project-local `-isystem`, even when the ordinary compilation-database entry and one admitted header identify an explicit local search relationship. This leaves real static navigation gaps in repositories that classify vendored headers as system includes.

## What Changes
- Admit a narrow held local `-isystem` class after explicit normal and quote search paths, retaining per-class order and opaque barriers.
- Require distinct ordinary directory identity for the newly admitted profile; refuse ambiguous duplicates or unproved aliases instead of guessing compiler behavior.
- Keep host search, compiler execution, preprocessing, raw extraction, SCIP precedence and existing external-only policy outside the expanded authority.
- Refresh the derivation revision for existing indexes.

## Impact
Product-level source-authoritative navigation, not a compiler or original-raw parity claim. The P224 extensionless guess and unbounded system-header original cases are unchanged.
