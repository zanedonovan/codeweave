## Why
A caller of a local method reached through a typed parameter, initialized local, or struct field should find its actual declaration, not an unrelated same-named method in this package. The existing factory, import and receiver-owner passes do not establish this source path.
## What Changes
Add a conservative Go derivation for direct concrete receiver types and one named field. Measure four previously unreplayed resolver groups end to end; retain unsupported cases as failures. No application execution, online dependencies or compiler dependency in the shipped indexer.
## Impact
Native heuristic graph publication and revision. Calls and impact are static navigation, not observed runtime execution. Compiler-owned files retain authority.
