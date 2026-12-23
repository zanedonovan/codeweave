## Why
A mapper may declare an SQL fragment for PostgreSQL and a statement for MySQL. The native index preserves the statement's databaseId but erases the fragment's selector, so navigation can join endpoints that cannot coexist in a MyBatis configuration.

## What Changes
Carry declaration-only database selectors for mapper fragments, and resolve literal includes by static selector compatibility and namespace. Do not select a deployment vendor or execute SQL.

## Capabilities
### Modified Capabilities
- graph-semantics: source-qualified, database-specific mapper inclusion.

## Impact
Rust template extraction, the local Java/XML wiring pass, and the derived graph revision. No network service, query execution or new MCP permission.
