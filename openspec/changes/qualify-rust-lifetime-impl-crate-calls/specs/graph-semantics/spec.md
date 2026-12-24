## ADDED Requirements

### Requirement: Source-qualified crate-root calls inside strict lifetime implementations
For the bounded ordinary lifetime-only inherent implementation profile, the indexer SHALL resolve an explicitly spelled Rust keyword-root crate path to a unique visible ordinary free-function declaration only when the exact raw call occurrence, argument count, declared local module path, physical module name authority, and exact non-compiler-owned source anchors bound to the initial admitted held-source reads are established.

#### Scenario: An explicit crate-root ordinary function is called
- **WHEN** a single unbounded lifetime implementation uses its matching bare owner type and lifetime argument, and a uniquely anchored method contains an ordinary non-turbofish explicit crate-root call with exact raw occurrence and arity
- **THEN** the graph records only the static source-qualified target declaration through exact admitted modules and visibility with its source coordinates and heuristic provenance, without receiver or runtime inference.

#### Scenario: Authority is insufficient
- **WHEN** the implementation has type/const/multiple/bounded lifetime parameters, a trait/where/conditional/opaque scope, the call is an alias, associated, generic or bare form, or the source/target/module evidence is missing, ambiguous, physically conflicting, compiler-covered or invalid
- **THEN** the new profile adds no speculative edge and does not broaden existing fallback, module or source authority.

#### Scenario: Published proof or candidate names change
- **WHEN** the same source bytes are observed under different physical module-spelling dispositions, an admitted caller/target/module source identity does not match its initial held read, or an authority change is detected before publication
- **THEN** the proof is re-derived under the current derivation epoch, or publication refuses a changed proof, rather than reusing a stale or fabricated edge.
