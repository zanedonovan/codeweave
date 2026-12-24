## ADDED Requirements

### Requirement: Explicit file-local selected first publication
On supported identity-bound local hosts, `sync ROOT --path PATH...` MAY first initialize an explicitly absent canonical external database or activate an explicitly initialized clean unindexed repository only when the root, archive, repo and selected names are all explicitly supplied on the command line and the selected files satisfy a certified file-local profile. All other first selected operations MUST refuse.

#### Scenario: Explicit bounded initial selected data files
- **WHEN** an operator explicitly names a new local canonical external archive, a valid repository and held checkout, and selects supported file-local paths with no incompatible policy or source facts
- **THEN** the CLI writes precisely those accepted tracked file rows and actual local facts atomically, including a real tracked file with zero nodes, and does not enumerate/read unselected source or retain bodies by default
- **AND** the result records the actual selected-only publication and status is `publishedUnqualified` with no full scan receipt or claim of current complete checkout coverage.

#### Scenario: Missing authority or unsupported prior profile
- **WHEN** explicit selection/root/archive/repo authority is absent or default-only, the archive/repo is unsafe, unknown in an existing archive, manually/unbound/fully published outside the existing ordinary scoped profile, compiler-owned/retained, or the requested selected profile is stale, malformed or unsupported
- **THEN** the new branch refuses without silently creating, clearing, rebinding, replacing or fully scanning that repository, without returning a successful partial result
- **AND** a failing initial source/policy preflight creates no database or lease, a previously absent main archive with any stale sidecar name is not authorized for initialization, and an already-created empty archive on later failure is not claimed to have been physically removed.

#### Scenario: Preserve the ordinary scoped lexical rejection before writer admission
- **WHEN** a selected request is not an exclusively supported file-local profile and contains an invalid ordinary scoped path or mixes ordinary and file-local paths
- **THEN** the CLI uses the existing ordinary lexical validator before opening the writer, preserves its precise rejection cause (noncanonical, excluded or unsupported plain source) alongside the full-sync context, and refuses the complete batch
- **AND** the refusal creates no database or writer lease for an absent archive, changes no published graph or revision for an existing archive, and does not normalize or broaden source acquisition.

#### Scenario: Explicitly widen selected scope
- **WHEN** an operator requests a different selected set or a tracked path has become missing, or an explicitly configured full reconciliation is separately requested
- **THEN** the initial selected-only profile refuses unsupported selected changes rather than deleting unrelated facts or broadening its source reads
- **AND** a separate authorized full index/sync performs its own actual full scan and may publish new full scan evidence; no reader, pending status, automatic selected-path operation or HTTP/MCP request grants new writer authority.

### Requirement: No inferred selection authority or complete checkout claim
The client MUST NOT infer selection authority from default/environment inputs, existing unbound archive path, arbitrary unknown scope, or refusal of ordinary scoped sync. The first publication and subsequent manual exact-same-set selected refresh SHALL report its selected-only scope and actual counts, not a full scan, runtime reachability, or source freshness.

#### Scenario: Selected-only publication or refusal
- **WHEN** selection authority or bounded scope is evaluated
- **THEN** only explicit admitted selections may publish; report actual selected-only counts and no full completeness claim.
