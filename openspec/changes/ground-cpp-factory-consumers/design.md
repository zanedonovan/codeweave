## Context
resolution.test.ts:3414,3440,3481 are complete original bodies. Raw native facts contain seven genuine sites, but provide only the caller spelling; the headers and implementations contain distinct name-sharing decoys.
## Goals / Non-Goals
Small source subset: explicit quoted local header, niladic static/free/member factories; simple local variables and references; direct niladic methods or a narrow string-literal conversion; exact unique out-of-line definition. Only use simple std::make_unique<T>() on a body supported by a visible standard <memory> include. No arbitrary templates, conversions, macros, active compilation database, virtual dispatch, namespaces or runtime address claims.
## Decisions
Gate on clean source, local declaration and includes, matching return/pointer/reference shape, source access, unique full signature per owner, graph-backed caller/callee; fail closed on shadow, overload, compiler-covered intermediate source or missing definition. Label standard-library spellings with their assumption.
## Risks / Trade-offs
Uninspected build flags and alternate standard library configuration remain unverified. Inferred source-level graphs do not replace compiler artifacts.
