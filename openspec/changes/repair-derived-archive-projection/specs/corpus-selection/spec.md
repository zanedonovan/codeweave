## ADDED Requirements

### Requirement: Derived repair uses only the unchanged certified ordinary checkout
Derived repair SHALL re-derive the exact published metadata-only ordinary source manifest under a bounded existing held-directory policy. It SHALL NOT grant broader authority to ordinary indexing or other callers.

#### Scenario: The live checkout matches the certified source manifest
- **WHEN** bounded metadata-only admission proves unchanged canonical ordinary JS/TS path/language set, absent unsupported policy/manifest inputs, and the same held checkout identity, no target rank hint or configuration/manifest/auxiliary input
- **THEN** repair SHALL use bounded single-link regular no-follow file descriptors and stable named/held checks, compute each actual source hash, verify against the exact prior manifest, and re-extract every file from checked bytes without persisting or returning them. The repair authority is the existing certified ordinary derivation only; no live broad framework/auxiliary source scan or reading unsupported bodies is authorized. At the final precommit fence it SHALL repeat the bounded census and verify each previously sampled leaf and every traversed ancestor's held/named identity and captured stamp (device/inode, ctime, mtime, size, link count and type), not merely the path set. A measured change to any such sample SHALL refuse before COMMIT.

#### Scenario: Current checkout is changed or outside admitted scope
- **WHEN** a required source is missing, new admitted input appears, path/config/policy differs, a link/nonregular/alias/replacement or uncertain policy is observed, or a declared budget is exceeded
- **THEN** repair SHALL refuse before graph publication and SHALL NOT follow an outside alias, read unapproved input bodies to guess a policy, silently skip files or fall back to broader sync. A same-size edit or rename/replacement after an initial sample but before that leaf/ancestor's final fence SHALL refuse when detected; unchanged size alone is never clearance. No global checkout-snapshot/freshness guarantee is implied by bounded reads; a mutation after the last successful check is outside the completed observation.
