## Why
A C/C++ parser must distinguish compiler-defined annotation macros, real identifiers and unresolved vendor syntax. Measuring just a few normalized tuples hides differences in what individual helper APIs change and which declarations remain reachable.
## What Changes
Expose independently selectable, bounded Rust C-family normalization rules using the same actual passes as indexing, plus the existing kernel's name-only helpers. Run 46 untouched reference assertions from 12 groups beside independent compiler-checked controls. Record actual abstentions/failures.
## Impact
Local C/C++ extraction and offline SDK only. No compiler execution or include expansion while indexing, no guessed cross-file calls.
