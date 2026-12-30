## ADDED Requirements
### Requirement: Verified literal filename Explore seed qualification
Ordinary Explore SHALL distinguish a verified literal short-extension filename from qualified-symbol and broad search syntax, and SHALL NOT admit weak lexical candidates solely due to the filename extension or literal directory prefix. Qualification and candidate selection SHALL occur within the same selected repository and read snapshot, before the bounded seed limit.

#### Scenario: An isolated filename among many extension and directory decoys
- **WHEN** a single literal indexed file such as `src/widget.ts` is explored
- **THEN** unrelated file and declaration candidates matched solely by `src` or `ts` do not consume seed or source slots, even if they precede the target in index order

#### Scenario: Meaningful stems and actual declarations
- **WHEN** repeated basenames, meaningful stem matches, exact short declarations, or graph-connected callers also exist
- **THEN** retain their existing bounded eligibility and explicit path priority; a matching extension in a file-node name or unrelated path is not by itself declaration evidence

#### Scenario: Nonliteral and scoped requests
- **WHEN** the original query is a qualified symbol, structured or multi-term expression, quoted/noncanonical filename, absent path, extensionless name, long-extension name, or a task-context/general-search request
- **THEN** use the existing retrieval behavior without activating the literal-filename seed rule

#### Scenario: Multiple indexed repositories
- **WHEN** an exact basename or path is present in another repository
- **THEN** select and qualify only within the requested repository, without suppressing existing authorized graph relationships
