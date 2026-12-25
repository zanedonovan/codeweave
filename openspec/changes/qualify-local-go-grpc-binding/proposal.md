# Qualify one local concrete Go gRPC registration

## Why

The existing unary gRPC registration recognizer accepts a fresh registrar, a single direct inline pointer literal, and a return. A common equivalent source form names that concrete pointer before passing it to the same generated service registration. The current three-statement gate cannot recognize the fourth declaration even when the value is unambiguously constructed in the same straight-line scope. This is a genuine navigation gap independent of historical name-only fallback parity.

## What changes

- Allow exactly one preceding local declaration of the same explicitly imported empty named struct pointer used by the direct registration call: a single short binding, inferred single `var`, or explicitly identical concrete pointer-typed `var`.
- Retain the current generated unary descriptor, module/import, concrete method signature, unique registration, descriptor non-escape and compiler-owned source vetoes; preserve the existing typed noncall edge and exact registration position.
- Reindex same-input archives under a new derivation epoch. Keep valid direct inline registrations unchanged; reject go/defer wrappers rather than treating their child call as a direct ordered registration.

No provider execution, data-flow engine, interface/DI/factory inference, streaming, arbitrary local aliases, parameters, malformed original fixture accommodation, new raw denominator, or parity credit.
