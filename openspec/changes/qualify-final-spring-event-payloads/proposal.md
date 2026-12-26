## Why

The Spring source event bridge currently requires an inline object construction. A typed parameter or a directly initialized final local containing a uniquely declared final event class has equivalent bounded source type evidence, but is currently omitted. The authored compiler-positive fixture is independent of the original invalid legacy generic-bound expectation.

## What changes

- Extend the existing Java event bridge to direct publications of explicitly imported or qualified final-class parameters and single direct `final T value = new T(...)` locals.
- Preserve the existing listener contracts, inline publication behavior, compiler precedence and uncertainty metadata. Require exact raw publisher calls and decline ambiguous or incomplete source authority.
- Do not infer records with missing declaration rows, arbitrary values, subtype dispatch, runtime delivery, registration, or new raw original parity.
