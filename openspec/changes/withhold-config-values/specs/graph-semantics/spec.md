## ADDED Requirements

### Requirement: Configuration key evidence excludes scalar values

The indexer SHALL derive Spring-compatible configuration key identities from structural key positions, not from arbitrary lines inside scalar values. It SHALL abstain on unsupported shapes rather than invent a key. This does not classify the raw opt-in source store as redacted.

#### Scenario: A multiline value resembles a key
- **WHEN** a YAML scalar contains a colon-bearing line or a Java properties value continues onto another physical line
- **THEN** the actual containing key remains navigable, but no value fragment is promoted to symbol name, qualified name, signature or metadata

#### Scenario: Operator explicitly retains bytes
- **WHEN** a project is indexed for raw code search with source retention enabled
- **THEN** literal text search may still find the original bytes and is documented separately from high-level agent display
