## 1. Scope and implementation

- [x] Seal the scoped draft and independently validate OpenSpec.
- [x] Implement bounded state write evidence, exact anchors and non-call graph provenance.
- [x] Validate focused native positive/negative, compiler-covered and coordinate controls.
- [x] Validate public impact and strict call traversal plus warm/fresh retraction.
- [x] Kill a selected meaningful ambiguity/alias mutation and restore pristine source.
- [x] Compare the actual unchanged original test against both implementations and record evidence without inflating the denominator.
- [x] Independently review final results and strict OpenSpec before publication.

## Actual acceptance

- Five resolver/attachment unit tests and two ArkUI integration tests pass. Warm deletion, declaration/annotation changes and re-add agree exactly with a fresh index; unchanged reindex does not publish. Existing call traversal excludes possible_render_impact while static impact retains it.
- Unchanged original `arkts-resolution.test.ts:184` with the exact source fixture and three static expectation sites: reference passes, previous native fails, candidate native passes. The previous native transport attempt missed the grammar bootstrap and was rejected; a real native extraction-probe bootstrap was bound before native retry, preserving the already accepted original reference. Both previous and candidate actual archive/typed graph checks confirm exact distinct endpoints; the candidate publishes only the two qualifying write-to-build relations at 8:4 and 12:4, not the read-only method and not calls. The original does not assert edge kind; the native kind intentionally differs from upstream calls. No claim of identical overall upstream traversal semantics or actual runtime rendering.
- Removing the array-escape guard compiles and fails the named negative (2 instead of 1); restoring the exact source passes all five focused unit tests.
