## ADDED Requirements
### Requirement: Source-free batch reads
A local read view SHALL look up exact symbol IDs in one published repository and one snapshot. It SHALL bound inputs and projected outputs, reject corrupt records or unknown repositories, omit absent IDs, preserve independent IDs with identical names and never return source, free-form metadata, or unverified legacy configuration values.
#### Scenario: More values than one parameter chunk
- **WHEN** a caller supplies 1,500 IDs, a repeated ID, and a missing ID
- **THEN** it receives only the matching distinct IDs from the scoped revision; a concurrent replacement cannot mix row generations.
### Requirement: Truthful local archive status
A local status check SHALL distinguish a missing database from a present but invalid archive, without creating either. A timestamp SHALL describe only a published revision. Product version and storage driver SHALL identify the actual implementation.
#### Scenario: Before first indexing
- **WHEN** the local CLI requests status for a missing archive
- **THEN** it reports that no archive has been initialized, without writing any files.
