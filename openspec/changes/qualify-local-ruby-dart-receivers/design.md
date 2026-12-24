# Design
Ruby: only ordinary same-unit, closed top-level class and caller declarations
can support a direct, niladic fresh receiver. Certify the exact class,
ordinary instance method, local stable assignment, call site and raw
instantiation identity; retain existing extraction facts rather than
manufacturing or duplicating them. Withhold on visible reassignment, custom
constructor, class reopening or duplicate declaration, inheritance, singleton
methods, changed visibility, dynamic mutation/loading, shadowed binding, or
compiler-owned endpoint. Runtime dispatch is not verified by indexing.
Controlled Ruby execution may validate a literal fixture's method owner and
source location; never execute arbitrary analyzed checkout code.

Dart: reuse the existing nominal class/signature catalog and exact CST
anchoring for an ordinary freshly constructed local or explicit nonnullable
parameter of a local declared class. The call site must reference that same
lexical binding, the unique compatible declared instance method, and an
unambiguous source unit. Reject unsupported imports/parts/extensions,
constructor forms, arity, write or shadow, unknown class identity or
compiler-owned endpoint. Public call-shaped navigation is marked possible
virtual dispatch, not a guarantee of implementation execution.
Run an authentic Dart compiler/analyzer and controlled inert driver on
the actual original literals and authored counterexamples, never execute
project setup or resolve external application dependencies.

No guessed external SDK/runtime, no relaxed authority, no additional
original declaration credit. Only checksum-verified tooling in bounded
scratch is eligible. If an SDK or source-semantic proof is unavailable,
its missing case remains explicitly unverified rather than forced green.
