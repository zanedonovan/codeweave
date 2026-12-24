## ADDED Requirements

### Requirement: Bounded named Go variadic declaration arity
For an otherwise qualified ordinary named Go factory-result member call chain, the graph MAY recognize one final named variadic parameter with a simple type identifier element and a fully supported named fixed prefix. The current pinned clean syntax tree MUST attest every ordinary prefix name, grouped or not. A parser-opaque prefix MUST NOT be reconstructed from adjacent source spellings. The graph MUST use the fixed-prefix minimum, not infer type compatibility or runtime execution.

#### Scenario: Ordinary direct tail arguments
- **WHEN** the exact observed inner and outer ordinary direct argument lists satisfy their unique declared fixed counts or supported Go variadic minima within the bound
- **THEN** the existing source-qualified member relation can identify the unique nearest supported member with its existing provenance

#### Scenario: Underflow or unsupported declaration
- **WHEN** a fixed-prefix count is unmet, a variadic tail is unnamed, nonfinal, complex or opaque, or the declaration or observed argument count exceeds 32
- **THEN** the relation is withheld without promoting a deeper member or choosing a different same-name factory

#### Scenario: A valid grouped prefix lacks named syntax proof
- **WHEN** a syntactically valid grouped Go prefix is represented without its full named fields by the pinned parser
- **THEN** the raw observed call remains available but the source-qualified member relation is withheld; this is not a declaration-count or compiler-compatibility assertion

#### Scenario: Existing unsupported call syntax and literal origin
- **WHEN** a call uses explicit slice expansion, tuple expansion, generics or other unproved arguments, or a niladic function-literal origin would require a variadic member
- **THEN** the existing conservative abstention applies; zero accepted variadic arguments do not make a declaration fixed niladic

### Requirement: Preserve scoped factory authority and cache lifecycle
The variadic declaration extension MUST NOT widen Rust, fixed Go, literal-origin, exact site, package/shadow, pointer/embedding, ambiguity or SCIP guards. Changed derived semantics MUST invalidate previous cache identity.

#### Scenario: Competing, covered or retracted source
- **WHEN** an unsupported nearer member competes, source/factory/target/embedding authority changes, or compiler coverage owns relevant proof
- **THEN** qualified edges are withheld or retract; no inferred replacement target is substituted, and warm publication agrees with fresh indexing

#### Scenario: Unchanged-source migration
- **WHEN** an old archive of the same input is synchronized with the new derivation epoch
- **THEN** it publishes the current graph rather than reusing a stale no-op, matches an independently fresh graph, retains the pinned old view, and a repeat no-op uses the current revision
