## Why

Existing C# extraction evidence exercises method groups and constant references, but the reviewed fixtures do not isolate a same-name storage assignment that would pass the raw defined-name gate, generated filename suppression with the same source, or removal of the sole shadowed constant target.

## What changes

- Add independent public raw/index extraction controls for lexical callback candidates, assignment storage, constant-value identity and generated path suppression.
- Preserve the existing graph policy and original parity denominator. No product or coverage exclusion changes.
