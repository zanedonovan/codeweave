## Why
Native indexing now records exact bodyless interface method declarations and direct implements sites, but local clients lack a focused declaration-family view.

## What changes
Add an explicit revision-bound interfaceFamily operation to the existing repository-local graph adapter. It accepts only the indexed native interface-signature ID, not arbitrary name/path input. The first profile reports same-file direct declaration evidence, bounded samples and explicit omissions; it never creates call edges, reads source, or estimates runtime dispatch.
