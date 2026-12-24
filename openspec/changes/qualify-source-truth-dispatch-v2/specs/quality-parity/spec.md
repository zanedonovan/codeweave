## ADDED Requirements

### Requirement: Versioned source-qualified adjudication
The verifier SHALL report the historical v1 source-truth and raw inclusion outcomes unchanged alongside explicitly versioned source-qualified v2 outcomes. V2 MUST bind the same actual subject, source fixture hashes and raw natural-pair inventory. It MUST NOT erase failures, change the original denominator, or interpret a supplemental source-qualified result as release qualification.

#### Scenario: Metadata-blind legacy judgment differs
- **WHEN** a single source-valid qualified implementation candidate is counted as a raw calls pair but rejected by the v1 natural-pair-only rule
- **THEN** v1, raw inclusion and their exact failures remain separately recorded; only v2 may assess the candidate using the independent typed evidence, with zero new original pair credit.

#### Scenario: Unexpected difference or stale evidence
- **WHEN** an unaffected previous source check fails, a different raw pair is missing, a fixture or subject changes, or any required actual observation is absent
- **THEN** v2 MUST fail closed; an exception for a named exact fixture cannot waive a different identity or silently suppress the failure.

### Requirement: Exact possible virtual source witness
For the pinned flattened Spring interface fixture, v2 SHALL distinguish a unique heuristic `calls` candidate qualified by exact `interface-impl` evidence, `possible-virtual`, and `runtimeVerified=false` from an ordinary invocation. It MUST verify source hashes, natural endpoints, occurrence and declaration site identity, publication qualifier and the absence of direct-call evidence. Unqualified or conflicting occurrences SHALL fail.

#### Scenario: Qualified declared implementation
- **WHEN** exact published source bytes contain the declared interface and direct implementation, with no compiler-owned definition/reference evidence, one matching persisted candidate at the actual interface method identifier, exact current qualifier and no direct call site
- **THEN** require exact current CLI callers/callees/impact and SDK callGraph to expose that sole same-site `possible-virtual` relation without truncation or partial evidence; inverse override and ordinary caller relationships remain required. This is possible source navigation, not observed runtime invocation.

#### Scenario: Removal, restoration and authority conflict
- **WHEN** the exact `implements` clause is removed, an unrelated/duplicate/ordinary same-pair observation appears, metadata/site/qualifier changes, direct-call evidence exists, or compiler ownership is introduced
- **THEN** the former literal candidate cannot satisfy v2. The precise no-implements control retracts candidate and inverse override, preserves ordinary callers, and restoring exact valid source recertifies in warm and fresh indexes. Compiler-owned evidence is separately adjudicated rather than mixed with the AST-only rule.

### Requirement: Specific invalid legacy event omission
V2 SHALL allow only the pinned legacy Spring event pair's absence when actual authenticated compile evidence proves the exact `ApplicationListener<E extends ApplicationEvent>` bound violation, the other three literal annotated pairs remain exact, and a separately corrected subtype compiles and publishes the fourth possible-source relation. Literal raw 3-of-4 stays a nonpass; no registration or delivery claim is permitted.

#### Scenario: Exact bound-invalid original and repaired subtype
- **WHEN** the exact six-file literal original is compiler-rejected for the stated generic bound, plain annotation listeners remain supported, and the corrected two-hop subtype produces the real typed legacy member with false registration/delivery flags
- **THEN** v2 may accept only the precise missing `cancel` to `onApplicationEvent` literal pair as source-justified; the raw missing pair remains visible, and wrong/missing/duplicate/other-root hierarchy controls must retract the corrected candidate.

#### Scenario: Incompatible or insufficient compile proof
- **WHEN** compiler/SDK/source hashes do not agree, the original instead compiles or fails for an unrelated/setup reason, the corrected source or graph does not succeed, extra legitimate edges are absent, or the invalid legacy candidate appears in the original
- **THEN** v2 MUST fail closed and retain the actual raw/reference result. No general compiler-error or framework waiver is introduced.
