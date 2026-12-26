## ADDED Requirements

### Requirement: Declared SvelteKit generated page and loader type imports

The bounded declared SvelteKit companion profile SHALL accept a single exact generated type-only import for the direct typed page prop or direct typed const server loader, independently, while preserving all existing package, layout, sibling and compiler authority and exact physical source coordinates. It SHALL emit a heuristic reference with runtimeVerified false and MUST NOT read generated type contents or infer runtime behavior.

#### Scenario: Explicit generated types

- **WHEN** an admissible declared project has an exact type-only named PageData import from './$types' followed by the direct exported data declaration with matching scalar type (or existing no-import form), and an own eligible sibling load declaration with an exact type-only named PageServerLoad import from './$types' and matching scalar type (or existing no-import form)
- **THEN** the graph SHALL publish only the existing route-local companion reference at its exact declaration coordinates.

#### Scenario: Competing or unsupported authority

- **WHEN** imports, aliases, annotations, statements, competing local module names, package or sibling authority, or compiler ownership make the new source proof ambiguous or unsupported
- **THEN** the affected inferred reference SHALL be absent and unaffected qualified siblings remain; warm and fresh results agree and restoration recovers exact revision.
