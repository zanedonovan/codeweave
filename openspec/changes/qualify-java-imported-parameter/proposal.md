## Why

Java calls through a directly imported, statically typed parameter currently lose their source-grounded cross-file declaration target, including default Lombok-projected accessors.

## What changes

Resolve a bounded direct parameter call when its import, lexical binding, source site, and public member declaration are independently unique. The only modeled members eligible are surviving default Lombok projections of ordinary source fields. Mark relationships as possible calls, not runtime or annotation-processor verification.

## Non-goals

No classpath loading, inferred runtime types, inheritance dispatch, general expressions, overload selection, arbitrary annotation processing, or unsupported external target.
