# Agent clients and daemon

## Purpose
Describe how independently running agents connect to the common index, and how an operator explicitly maintains it outside an agent session.

## Requirements

### Requirement: Client integration is explicit
The CLI SHALL support local stdio connections and client configuration examples without requiring Google services. Printing example configuration MUST NOT modify an actual agent profile.

#### Scenario: Discover settings without installing
- **WHEN** an operator requests a client configuration example
- **THEN** a usable command/configuration is returned without editing an existing agent setup.

### Requirement: One writer, independent readers
The local watcher/daemon SHALL use the writer lease for its database; ordinary MCP clients MUST remain readers. Service installation, watch startup and source retention are separate operator decisions.

#### Scenario: Competing publisher
- **WHEN** a second cooperating writer tries to take the same database lease
- **THEN** it fails rather than publishing concurrently outside the writer protocol.
