# Design
Reuse the existing closed local prototype rule, exact source coordinates,
unique declaration and raw call-site identity. In the new Luau profile require
an ordinary niladic unannotated table factory, supported numeric method
return annotation with a literal numeric body, and a closed local caller
with a supported numeric return annotation and explicit terminal return
through that freshly assigned local receiver. Decline arbitrary structural
types, generic functions, typed receiver declarations, unsupported
annotations, ambiguous method declarations, mutation, escaping tables and
shadowed loaders. Label possible source navigation rather than executed
runtime. Do not alter the previous Lua profile. Use authenticated Luau
official archive checksums, actual analyzer/compiler and controlled VM
execution of the two literal inputs or explicitly corrected authored
controls; no arbitrary project execution. Warm/fresh and compiler
authority tests must preserve the same source constraints.
