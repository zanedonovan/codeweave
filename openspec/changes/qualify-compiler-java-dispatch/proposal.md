## Why

Compiler-authenticated Java implementation relationships can identify the
exact implementation of each overloaded interface declaration without a
same-name mesh. Valid source declaration anchors alone do not authenticate
a fabricated cross-overload compiler relationship. The currently sealed .73 source already distinguishes
actual Java compiler declaration names and ordinary invocations. The
remaining hypothesis is that its graph preserves genuine compiler
`overrides`/type relations but lacks the qualified **possible virtual
navigation** from an interface declaration to its concrete implementation.

This hypothesis MUST be confirmed against the real previous .73 CLI and
actual official SCIP producer before this draft is promoted to an active
change or any production code is written. If the official producer does
not supply the necessary relationships, the source cannot be authenticated,
or exact public navigation already works, stop: do not infer a defect.

## What changes (conditional on actual old defect)

Add a bounded publication bridge for precisely matched Java compiler-owned
interface and concrete implementation declarations. Derive a qualified
possible-virtual navigation edge only from their actual complete compiler
symbols and actual oriented implementation relationship(s), plus exact
source owner, declaration, ordered source parameter/return identity and
supported concrete body. Require a complete bounded method-family/candidate
census (at most 32 unique declarations/candidates per affected family);
33, incomplete or ambiguous evidence means abstention, never truncation. Retain the authoritative
compiler relationship itself. Never synthesize a source invocation or
select one runtime implementation on this basis.

Keep AST-only Java dispatch separate; it cannot bind a compiler-covered
endpoint. Explicit authorized coverage removal retracts the compiler-derived
candidate and compiler fact; an independently recertified AST-only candidate
may appear with its own distinct evidence, but is not retained compiler authority. Compiler relations, raw declaration identity, primary source
coordinates, coverage authority, archive revision and publication atomicity
remain intact. Full sync rederives this evidence; unsupported selective
publication retains its existing fail-closed behavior.

The unchanged original `scip-derived-bridges.test.ts` at pinned upstream
`0be8aa41994daa80a3f2262bed4c6ff12dc4494b` (file SHA256
`dbb093b304f7ffed891bc38a395d75c242e09ecb5f8d21b032ff96f5ddec31a6`)
contains lines 126 (2 expects), 134 (1), 143 (2). All three were native-red
in the actual .73 full SCIP 24-body receipt (13/24 pass), with 134/143 also
in the unchanged fixed 13-body/50-expect cohort (6/13). Their Java source
overloads are real, but original hand-authored SCIP ranges 0..5 are not
the actual declaration names; the no-artifact test asks for an incorrect
2×2 name mesh. Do not repair those results by trusting synthetic ranges,
duplicating same-name edges, changing denominators or presenting a corrected
artifact as an unchanged original pass.

## Impact

Possible public callers/callees/impact/SDK navigation, compiler artifact
authority and warm/fresh publication correctness. No network/compiler
execution in Codeweave, no runtime-dispatch claim, no new upstream parity
credit, no release or token-savings claims. Preserve existing source-only
candidate and direct static-flow semantics.
