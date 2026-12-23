## ADDED Requirements
### Requirement: Preserve explicit generated Go basenames as hints
The shared filename classifier SHALL recognize the terminal basename suffix .generated.go for census reporting and search ranking, without excluding any source.
#### Scenario: An ordinary and a generated-looking Go file declare the same symbol
- **WHEN** two otherwise comparable indexed declarations are in an ordinary Go source and a file ending in .generated.go
- **THEN** both are queryable and the ordinary implementation ranks ahead of the generated-looking one.
#### Scenario: Directory and extra-token decoys
- **WHEN** a basename occurs below a fixture directory or its generated marker is separated from the final extension by an unrelated token
- **THEN** fixture precedence remains unchanged and that unrelated token is not itself a generated filename signal.
