## Why

Function-pointer registration tables often contain handler references in a different translation unit. The existing shared-header value evidence accepts flat pointer arrays but does not recognize a bounded typed struct slot, even when the exact original function-value site is available.

## What changes

- Qualify a C-only fixed static array of a complete local two-field struct (pointer-to-const-char label followed by one supported primitive function-pointer field) with exact positional literal initializer rows.
- Reuse the default selected shared-header declaration and unique compatible definition proof, raw reference identity, value-reference policy and SCIP veto.
- Keep C++ aggregate layouts, arbitrary fields, undeclared handler matching, casts, macros, dynamic dispatch and pointer flow outside scope. The historical original C630 fixture omits the function declaration; no original-case parity gain is claimed.

## Capabilities

- `graph-semantics`: explicitly declared C registration-table function values.
