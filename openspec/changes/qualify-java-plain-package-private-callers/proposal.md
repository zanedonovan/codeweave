## Why

Java's source-level package-private caller class or method visibility does not prevent invocation of public members on an explicitly imported direct parameter. The existing source bridge currently admits only explicit public caller class and method, despite already supporting exact imported ordinary and modeled accessor targets.

## What changes

- Admit the exact no-modifier caller class and/or method when the direct parameter is an unqualified imported declaration with exact owned raw evidence.
- Keep the existing public/public behavior, qualified and constructor-field profile, target visibility/signature, shadowing, ambiguity and compiler precedence.
- Advance the derivation to .120.

## Impact

Source-backed navigation only. No package-private target relaxation, classpath or module resolution, annotation-processing or runtime claim. The original Lombok multi-annotation/builder case remains independently unqualified.
