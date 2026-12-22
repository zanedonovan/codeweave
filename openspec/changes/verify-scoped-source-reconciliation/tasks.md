- [x] Verify remaining unchanged original 12 sync tests in two real lanes; show any intentional failures separately.
- [x] Implement scoped certified JS/TS selected source reconciliation, previous-revision/checkout/config safety gates, checked path count, no retained source by default.
- [x] Add actual resolution attempt counts and source-certified typed imported helper calls, retraction, ambiguity/SCIP/retention controls.
- [x] Prove dirty sibling isolation, failure rollback, add/delete/no-op/dedup, equivalence to fresh logical tree, and corrected import rebind/park.
- [ ] Independent read-only review and integrated immutable QA.

Owner code and the 12-body source-bound replay are reviewed. Three beforeEach assertions still fail on the original forbidden global association; see verification/sync_remaining. Cross-owner immutable archive coverage/mutation gates remain separate.
