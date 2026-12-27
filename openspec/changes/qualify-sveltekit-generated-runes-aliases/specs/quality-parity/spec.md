## ADDED Requirements

### Requirement: Exact generated SvelteKit type binding in route-local data navigation

The indexer MUST admit only the exact existing generated SvelteKit local PageData or PageServerLoad type binding, including a bounded direct named alias, when deriving a page-to-server-load reference.

#### Scenario: An exact generated alias
- **WHEN** a single statement-level type-only import from './$types' names the reviewed generated type under a direct local alias
- **THEN** the corresponding direct declaration MUST annotate that exact local identifier, preserving the original source and target authority.

#### Scenario: A direct typed Svelte 5 data declaration
- **WHEN** the admitted page declares one shorthand data binding using a single required typed data property with the exact generated local PageData binding and a direct empty '$props()' initializer
- **THEN** the existing route-local server-load relationship MAY be published at the exact source occurrence under all existing project and indexed authority guards and a single exact held Svelte 5.28.2 dependency declaration.

#### Scenario: Svelte version authority is missing or conflicting
- **WHEN** the held Kit manifest does not declare exactly one admitted Svelte 5.28.2 dependency or contains incompatible, conflicting or out-of-scope Svelte declarations
- **THEN** the newly admitted generated rune profile MUST abstain without changing the established plain, classic or loader-alias authority.

#### Scenario: Unsupported syntax or authority
- **WHEN** a generated binding is foreign, mismatched, combined or non-type-only, the data declaration has unproved members or call syntax, or the route has competing source, manifest or SCIP authority
- **THEN** this generated navigation proof MUST abstain rather than synthesize a wider relationship or substitute a namesake.
