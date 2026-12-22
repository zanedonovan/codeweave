## Why
Native resolution misses a Scala object factory's direct/inherited method and a PHP named static factory returning self. An upstream Scala "case-class" fixture declares an ordinary class instead. Never assume a Scala version to make that fixture pass.

## What Changes
Attach source-proven static possible callees for bounded Scala and PHP call shapes. Preserve compiler ownership, scope, correct sites and warm invalidation. Retain the original plain-class exception and add a real case-class control.

## Capabilities
### New Capabilities
- None.
### Modified Capabilities
- `graph-semantics`: source-bound Scala object/case-class and PHP self factory calls.

## Impact
Local indexing only, no interpreter, compiler, class loader or network.
