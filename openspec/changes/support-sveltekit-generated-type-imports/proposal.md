## Why

The declared SvelteKit page companion profile currently rejects standard generated type-only imports. The actual old source-only matrix has one plain relationship and three typed combinations without relationships, despite exact package declaration and raw declarations.

## What Changes

Admit a single exact local generated type-only import for each direct supported page and server load declaration. Keep the existing package, layout, sibling and compiler authority; reject competing local modules. Preserve raw extraction and existing no-import behavior.
