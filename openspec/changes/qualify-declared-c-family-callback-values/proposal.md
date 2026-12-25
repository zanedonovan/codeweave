## Why

C and C++ source can assign a declared function to a typed pointer array in a different translation unit. Existing shared-header primitive navigation handles direct calls but leaves these exact function-value observations unresolved. Do not recover cross-file names by repository-wide guesses or conflate registration with invocation.

## What changes

- Qualify bounded, fixed, file-scope primitive function-pointer array initializer values when both translation units include the same admitted literal header and an exact declaration and unique compatible definition are present.
- Emit references at existing function_ref sites, maintaining raw extraction facts and the existing value-reference policy; do not infer runtime dispatch or widen ordinary direct call, struct-table, overload, compiler configuration or pointer-flow behavior.
- Verify exact C17 and C++17 authored fixtures via compiler link without execution, old/candidate graph comparison, native negative controls, and a real selected fault/restoration. The historical original C630 fixture omits the function declaration and stays outside this scope.

## Capabilities

- `graph-semantics`: declared shared-header C-family function values.
