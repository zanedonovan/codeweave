# What “without Google” excludes, and what it does not

The original upstream Vitest configuration at [0be8aa4](https://github.com/cloudspannerecosystem/spannercg/tree/0be8aa41994daa80a3f2262bed4c6ff12dc4494b/__tests__) covers **227 test files, 2,915 static test declarations**. This audit ran no product tests. A declaration can be parameterized, skipped, contain many assertions, or overlap a behavior elsewhere. None of these counts is a pass rate or a new release denominator.

| Planning bucket | Files | Declaration sites | Disposition |
|---|---:|---:|---|
| Local-primary | 131 | 1,936 | Prioritize source, graph, import, search, client, SQLite and navigation outcomes. Specific old mechanisms are not assumed necessary. |
| Provider fixtures mixed with portable behavior | 46 | 313 | Review each assertion. Use an independently verified local/team equivalent where it exists; keep the literal gap visible. |
| Host, transport or policy-dependent | 44 | 602 | Includes both useful capabilities and JS/WASM, installer or filesystem-authority differences; not a waiver bucket. |
| Provider operations only | 6 | 64 | These exact Google-specific setup/deployment mechanisms are not requested. This is not a pass, skip instruction or certification of a replacement. |

The six provider-operation suites are `connection-profile` (18), `engineer-setup` (9), `omni-setup` (14), `setup-wizard` (11), `spanner-preflight` (8), `terraform-template` (4). The last checks distribution of the Google deployment module, **not** parsing Terraform in user repositories. These six do not set a maximum on nonportable assertions elsewhere, and the 90 mixed/host files are not silently excluded.

**Examples that prevent the wrong conclusion.** [spanner-store](https://github.com/cloudspannerecosystem/spannercg/blob/0be8aa41994daa80a3f2262bed4c6ff12dc4494b/__tests__/spanner-store.test.ts#L314) compares callers, callees, impact and BFS against SQLite. [stored-source-omni](https://github.com/cloudspannerecosystem/spannercg/blob/0be8aa41994daa80a3f2262bed4c6ff12dc4494b/__tests__/stored-source-omni.test.ts#L157) asserts checkout-free reads and default opt-out. [registry-failure-matrix-omni](https://github.com/cloudspannerecosystem/spannercg/blob/0be8aa41994daa80a3f2262bed4c6ff12dc4494b/__tests__/registry-failure-matrix-omni.test.ts#L453) includes SCIP artifact safeguards and neighbor isolation as well as a vendor-specific ledger TTL declaration. Never discard such suites based on filename, dependency names or absence of Google credentials.

**Priorities, not a feature-completeness claim.** In the [92e0783 immutable inventory](../quality/92e0783/vitest-inventory.json), the following suites had no unchanged original body outcome attributed. This does not imply the product has no other tests:
1. `config-secret-redaction` (7), `node-file-view` (9), `mcp-stale-slice` (6), `source-provider` (9): keep structural keys; never confuse retained, current, stale and absent bytes; do not broaden remote filesystem authority.
2. `same-name-disambiguation` (6), `explore-blast-radius` (4): verify the correct definition, actual dependencies and direct/transitive test evidence. Report unknown influence as unknown.
3. `mcp-tool-allowlist` (7), `mcp-tool-annotations` (4), `portal-code-search` (22): compare public discovery, read-only policy and scope-safe search behavior separately from exact renderer/endpoint formats.
4. Installer: extend migration/ownership checks without mimicking automatic approvals. Preserve literal differences about managed keys, prompts, extra permissions and cross-profile cleanup; check real files, provider clients, siblings, instructions, idempotency and negative controls for each proposed equivalence.

The [ledger](ledger.json) has one entry for **every** suite with the SHA-256 of original bytes, an ordered AST-declaration digest (line, extent, form, title and any dynamic marker), scope reason and concrete witness line/title pairs. Witnesses are examples, not claims that all assertions share one cause. The underlying subject is the ordinary original source, not a generated mirror. Recompute with the pinned clean original checkout and its installed TypeScript dev dependency:

```sh
python3 -B verification/scope_audit/verify.py ../upstream
python3 -B verification/scope_audit/test_verify.py ../upstream
```

The checker verifies the exact pin, all 227 paths/content hashes, every complete declaration-set digest, witness identities, all bucket totals, the reviewed editorial classification fingerprint (an accidental-change guard, not external attestation) and the six provider operation names. The audit is separate from tests, CI release decisions and raw/adjudicated reports; **nothing here filters test execution or changes a release gate**. It does not evaluate token savings.
