## ADDED Requirements

### Requirement: Explicit matching checkout source for local task context
The local Unix CLI SHALL support `context --checkout-source PATH` only with literal operator-selected `--db` and `--repo`. It SHALL hold the exact checkout identity and one published read view and verify selected displayable indexed file content against its recorded SHA-256 before returning bounded snippets.

#### Scenario: An indexed unretained file matches its selected checkout
- **WHEN** an operator explicitly selects a matching local checkout and ranked task context
- **THEN** return bounded snippets from the actual matching bytes, labelled verified checkout, with the indexed revision and line span, no retained source write, and unchanged default context behavior.

#### Scenario: Source content or authority differs
- **WHEN** the current file differs even at identical size and mtime, is absent, protected, or exceeds the smaller context bounds
- **THEN** return no source for that file; report the checked disposition rather than asserting freshness.
- **WHEN** checkout, selected repo/archive identity, path, linked/nonregular source or other authority is invalid or changed during the operation
- **THEN** fail closed without partial source output.

### Requirement: Preserve retention and transport authority
The local checkout-source option SHALL NOT populate retained source, execute project code, read unrelated files, infer a root from client input, or be exposed in generic query, MCP, HTTP, daemon or remote alias tools. Default source retention and default context behavior SHALL remain unchanged.

#### Scenario: Source and transport bounds
- **WHEN** source is not requested, code limits are zero, or a request attempts to supply a checkout through a shared query/transport
- **THEN** no new disk source access is authorized and existing query options remain strict.
