## Why
A package dependency, a class construction, and an isolated routing snippet support different answers. Ignoring manifest-only projects or guessing handler targets from names misleads navigation.
## What Changes
Report declared React dependencies separately from graph implementation. Resolve conservative same-file Python class constructions. Inspect Go routing syntax without a project, and publish only a source-identified net/http registration with a compatible local handler.
## Capabilities
### Modified Capabilities
- `graph-semantics`: declaration, construction and registration evidence.
