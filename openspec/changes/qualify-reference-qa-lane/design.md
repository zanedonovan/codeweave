## Decision

Use the existing candidate workflow and one explicit read-only push branch pattern. The four-host native matrix and archive verifier remain required: whole-body provenance depends on the verified four-target checksum manifest. Source-truth and whole-body run after verification; full-local inventory runs after whole-body completion even if that gate is non-success, provided the run was not cancelled and verification succeeded.

Reuse pinned reference sources, archive bindings, existing raw checks, compiler controls, gate decisions and always-run evidence uploads. The full-local inventory remains non-success when coverage of recognized original scenarios is incomplete. Missing artifacts are not substitute passes.

Skip Homebrew, workspace coverage and the separate strict mutation job on this push route. Preserve the existing source-truth and whole-body decision mutation controls. The draft job remains available only through an authorized tagged manual run with all its original dependencies. Stable promotion and prior QA routes remain unchanged.

## Acceptance

Local route-model regression covers the new branch, invalid branch names, prior scoped routes, tags, manual strict and draft inputs, and verification/cancellation dependencies. Actual hosted measurements are qualified only from the same exact run and attempt.
