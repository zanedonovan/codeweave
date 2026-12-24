## ADDED Requirements

### Requirement: Bounded source-free local index visibility
The local SDK SHALL support a publication-scoped exact metadata inspection contract for node identities and explicit local stored relationships, using a single pinned SQLite read view and existing bounded exact operations where available. Raw stored row cardinalities SHALL be distinguished from materialized navigation and unresolved compiler reference sites.

#### Scenario: The independently observed old local contract is already satisfied
- **WHEN** the independently observed old local contract is already satisfied
- **THEN** the verification SHALL reuse that production surface rather than create a duplicate API.

#### Scenario: An indexed repository is inspected with exact selectors
- **WHEN** a caller explicitly selects one published repository and requests admitted exact node ID/name/kind/file or literal prefix/substring operations with valid bounds
- **THEN** the returned metadata SHALL come from validated local node/file ownership at that publication, preserve native IDs and actual source coordinates, exclude host/source content and foreign repositories, and indicate complete bounded results or an explicit refusal rather than ranked-name substitution.

#### Scenario: A literal bounded catalog is distinct from ranked or wildcard search
- **WHEN** actual original NOCASE co-location-ranked exact-name, LIKE wildcard substring, bounded prefix-range search and native literal case-sensitive exact catalog are compared
- **THEN** the respective real operations, finite limits, ranking/membership and case, wildcard and supplementary-character differences SHALL remain explicit; matching a source-backed positive literal membership SHALL NOT imply universal search-contract or ranking parity.

#### Scenario: Both-direction and induced edge inspection
- **WHEN** a caller requests local explicit stored incoming, outgoing, both-direction or induced edges for admitted exact node IDs and optional kinds
- **THEN** actual nullable sites, raw kind and trustworthy stored provenance, qualified possible/contract/redux site evidence and row multiplicity SHALL be preserved; both-direction output SHALL retain one ordered occurrence per matching leg (including an internal edge in both legs), induced output SHALL include only rows with both endpoints selected, and unresolved/foreign compiler symbols SHALL NOT be guessed as local edges. A positive sparse qualifier SHALL require exact matching current publication revision, endpoint/site/kind/provenance; missing or stale authority SHALL remain unknown rather than direct. Existing normalized visible LocalGraph (including function_ref normalization, other provenance and unique admitted SCIP joins) SHALL NOT be represented as raw stored rows.

#### Scenario: Published raw counts and diagnostic completeness
- **WHEN** exact local row counts and histograms or scoped adjacency are requested
- **THEN** exact published raw node, file, explicit edge and reference-site totals SHALL be identified separately from visible navigation, with file language/node kind/edge kind counts and existing scan-state distinction; an over-budget, corrupt, unindexed or otherwise untrustworthy requested projection SHALL fail explicitly or report unknown/incomplete, never call a sampled prefix an exact complete count.

#### Scenario: Exact snapshot visibility during mutation
- **WHEN** a real source file is removed or restored and the writer syncs a new revision
- **THEN** one pinned older read view SHALL retain its prior metadata/edge identities while a new view observes the actual current published graph; deleted nodes/files SHALL NOT appear in new exact results and incoming/outgoing stale endpoints SHALL NOT survive. Source-free inspection SHALL NOT implicitly publish/repair/read checkout source or disclose previously revoked retention.

#### Scenario: Bounded or malformed request
- **WHEN** requested IDs, selected output rows/bytes, JSON decode, path syntax or ownership evidence exceed the documented finite budgets or are malformed
- **THEN** the read operation SHALL refuse explicitly before returning an apparently complete partial result, preserve the current archive, and never broaden to other repositories or arbitrary SQL/filesystem lookup. Existing exact ID batch raw projected-string and decode budgets SHALL remain distinct from a new catalog's actual serialized-output budget.
