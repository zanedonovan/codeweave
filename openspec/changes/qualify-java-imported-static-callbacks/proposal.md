## Why

Java emits method-reference value observations with exact terminal token sites, but imported cross-package provider declarations are not connected by the existing same-package callback resolver. Coding agents need a narrowly qualified declaration link, not a guessed invocation or classpath.

## What Changes

- Recognize an explicit imported static provider reference under a bounded ordinary local Java functional-interface context.
- Qualify only unique public static declarations with exact primitive signature in the same conventional admitted project/source-set boundary.
- Keep callback reference identity and ordinary call behavior unchanged; retract unsupported facts on normal reindexing.

## Impact

Java static graph navigation. No new classpath loader, build execution, runtime callback claim, public API field or original raw comparison credit.
