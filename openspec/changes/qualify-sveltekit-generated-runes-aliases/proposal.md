## Why

The declared SvelteKit page companion resolver currently recognizes exact generated type imports only when they use their original local names and the classic page declaration. Standard Svelte 5 typed `$props()` declarations and simple named type-import aliases with exact matching annotations therefore lack same-route navigation.

## What Changes

- Allow an exact named alias of the existing generated PageData or PageServerLoad type-only import, carrying its actual local binding into the existing scalar annotation proof.
- Admit a single direct typed Svelte 5 page data destructuring declaration using the exact generated PageData binding and a zero-argument `$props()` call only with the same held manifest declaring the witnessed exact Svelte 5.28.2 dependency.
- Preserve the existing package/layout/sibling and physical generated-module competitor guards, SCIP precedence, raw extraction, and no-import controls.

## Impact

Static source-authoritative navigation only. No generated source interpretation, runtime loading, arbitrary runes transformation, or unchanged-original raw gain.
