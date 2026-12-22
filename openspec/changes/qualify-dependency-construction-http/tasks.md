## Implementation
- [x] Record revision-scoped manifest declarations, with source/link/policy boundaries.
- [x] Add Python and Go typed bindings, leaving unsupported cases unresolved.
- [x] Implement bounded Go / GoFrame fragment observations and dependency inspection.
## Verification
- [x] Replay 14 unchanged Go bodies and all 14 extended resolution diagnostics; retain every natural failure.
- [x] Verify actual CLI publication, cold/warm retraction, scoped negative controls and hermetic Python/Go runtime counterparts.
- [x] Independent read-only review and targeted mutant checks; scope receipts explicitly.

## Scoped receipts (not overall release acceptance)
- Product source/tests `6bb7830`, integrated epoch `a118d57`; independent read-only review accepted the declared/static/source-only contract. `verification/framework_route_bodies/phase14/go14.json`: 14/14 untouched original Go/GoFrame bodies on both lanes, 23 static expectation sites; 13 inspect parser fragments, one inspects go.mod dependency spelling. This is not a Go module validator or GoFrame runtime test. Same compiled SDK retained 28/28 prior framework bodies in `old28.json` (not additional).
- `phase14/public.json` binds the actual CLI and test fixture. Manifest-only React presence, nearest-owner denial, unsafe/alias/malformed declarations and removal; after Python rebinding, initial instantiates→class becomes only an ordinary reference→variable. net/http register→handler navigation is source-only; in-process Go httptest separately served 204 vs 404. Removing registration retracted its graph route. `web_routes` 7/7 Rust tests passed (5 new).
- `phase14/resolution14.json`: same prior 14 project bodies (52 static assertions), unchanged reference 14/14, combined Rust 12/14. Our #916 and #992 now pass, TS #1068/#1312 and Java #1372 require peer-owned changes. C# #1430, #1483 remain genuinely red. Do not count this as 14 new titles. Artifact-specific outcomes predate the final cache-epoch integration; independent combined freeze remains a separate gate.
- `phase14/mutations.json`: four selected compiled production faults each killed at the named Rust test, baseline 7/7. This receipt tests a pre-epoch combination with the same focused source bytes; immutable combined SHA, workspace coverage and release acceptance are separate. No inferred percentage or token saving.
