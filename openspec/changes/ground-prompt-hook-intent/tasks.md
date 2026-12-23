## Implementation
- [x] Bound multilingual intent and evidence in the explicit local stdin adapter. See native `prompt_evidence::tests` and `prompt_intent::tests` at 8df75fd.
- [x] Replay 22 unchanged classifier and five public graph-query bodies: `verification/prompt_intent/original-observed.json`, 27/27 in both lanes, 126 observed assertions each.
- [x] Exercise real CLI, source privacy and repo isolation, SDK corroboration and negative controls. See `verification/prompt_intent/public-observed.json` (84 checks, including old/current contrast); three separately compiled selected faults caught in `mutations.json`. Independent read-only review accepted the bounded implementation. Hints are not an exhaustive listing of same-named declarations.
