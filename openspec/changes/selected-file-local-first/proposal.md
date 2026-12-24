# Explicit selected-file-local first publication

## Why
The pinned original `extraction.test.ts` tests at lines 6806 and 6837 explicitly
index named YAML/Twig/properties files in an initially empty repository. Each
body makes four assertions about the actual result, indexed/skipped file counts
and exact persisted path/language pairs. The `.73` whole-body census records
48/48 original and 46/48 native on this fixed 48-body profile, failing those two
at `SourceScope: selective sync requires existing publication`. The frozen
`.74` source still requires an existing database, bound published checkout, and
certified ordinary JS/TS proof for `sync --path`. Actual immutable `.74` old CLI
reproduction is a mandatory first gate, not inferred green/red evidence.

An operator should be able to explicitly publish known file-local facts for a
bounded named subset, without a full-repository scan or pretending that an
unselected checkout is indexed. This is a general capability by a narrow
source-fact certifier, not a bypass for two fixture extensions, a hidden
full scan, a tolerant parser mode, an automatic daemon feature or an archive
repair operation. Full-project completeness remains unknown.

## What changes
- Add an explicit local first-publication branch to the existing `sync ROOT
  --path PATH...` operation only for a certified file-local profile and fully
  command-line-selected canonical archive/repository/checkout. A newly absent
  explicitly named archive or a valid explicitly initialized unindexed marker
  can become selected-only; no existing full/manual/retained/SCIP/foreign scope
  is overwritten by this branch. Existing ordinary scoped update authority is
  unchanged.
- Apply per-language native fact certifiers; the initial supported profile is
  YAML/YML, Twig and properties extension-to-detector pairs **only when the
  extracted facts meet the exact local allowlist** (not Play `conf/routes` or
  `.routes` detector aliases). Zero-node tracked files are real file rows.
  Actual structural configuration key identities are allowed only under the
  exact key-only privacy contract; unexpected refs/edges/diagnostics/metadata
  are outside this first certifier.
  No arbitrary unsupported references, raw source storage or dependency guesses.
- Persist an exact bounded selected-only revision and certificate in one local
  SQLite transaction. Existing `index.state=publishedUnqualified`, `scan:null`
  and scoped checkout provenance continue to say no full scan occurred. Older
  readers remain supported without a schema bump. No scan-completeness or rank
  hint receipt is synthesized. Exact same selected set permits manual warm
  repeat/edit; broader scope, missing selected leaf or unsupported policy
  requires an explicitly authorized full operation in this initial tranche.
- Guard exact canonical schema, genuinely empty marker (including optional
  rank-hint table), actual canonical directory-entry spelling and distinct
  path/ancestor inode admission (case-insensitive aliases fail closed),
  checkout/archive/lease identities (retained created inode/parent checked
  before SQLite initialization, stale sidecars on absent main rejected),
  source sample stability,
  compare-and-swap and peer ownership. Preserve old SQLite readers and roll back
  all graph/evidence changes together on failure.
- Measure actual unchanged upstream 48 bodies against both old and new CLI
  with unchanged transport, preexisting paired cohort only. Add independent
  authority, actual selected body/read-list observation and a negative
  unselected-open/list mutation, fresh/full transition, canonical-spelling
  alias refusal, rollback controls and viable targeted compiled mutations. No
  denominator inflation or release claim.

## Scope
Capabilities: `cli-mcp`, `corpus-selection`, `graph-storage`, `quality-parity`.
Initial target hosts are macOS/Linux identity-bound handles only where actual
entry spelling can be certified without checkout enumeration. A platform or
volume that cannot certify the spelling abstains; actual Mac-insensitive
coverage must be measured, or explicitly marked unverified, not inferred from
Linux. No new HTTP/MCP write endpoint, source
provider, global scan observation, permission relaxation or backend.
