## Why

The existing Razor imported-field profile stops at the first method in an `@code` block. An actual source-only project with explicit `_Imports.razor` and two ordinary field declarations loses both navigation targets when an ordinary method is added, despite unchanged raw field references.

## What changes

Accept bounded ordinary mixed Razor code with direct simple private fields and ordinary non-generic methods, reusing the pinned C# grammar and original raw coordinates. Require explicit namespace and same-project class authority under a stricter complete held source census for this new Linux profile. Preserve ordinary behavior; no generated code, method calls, dependency injection, runtime or unchanged-original raw gain.
