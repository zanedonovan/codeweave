## ADDED Requirements
### Requirement: Legacy Django URLconf include dependencies
The indexer SHALL recognize named imports of `url` and `include` from `django.conf.urls` within the existing static Django URL-list resolver. Its route-to-file dependency MUST NOT assert runtime compatibility or execution.
#### Scenario: An explicitly imported legacy URL factory includes a local URLconf
- **WHEN** a module-level URL list uses those unshadowed bindings with a literal path and uniquely resolved included Python module
- **THEN** the ordinary route-to-file import makes the root URLconf a dependent of the included file, without changing Python module search or adding a call.
#### Scenario: The binding or target is not proven
- **WHEN** the factory or include binding is missing, foreign, or rebound, the include is bare, or the target is missing or ambiguous
- **THEN** the indexer MUST NOT infer the legacy route-to-file edge from its spelling.
