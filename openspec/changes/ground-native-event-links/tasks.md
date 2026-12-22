## 1. Ground source identities
- [x] 1.1 Recognize imported RN emitter + stable local subscription binding and distinguish callbacks from wrapper registrations.
- [x] 1.2 Recognize bounded source declarations for Android ReactPackage + Java send site and Objective-C RN export + send site.
- [x] 1.3 Gate links on package/owner uniqueness and compiler-owned scope. Publish only typed possible relationships and invalidate derived cache.

## 2. Verify and release
- [x] 2.1 Preserve all three original unbound cases as abstentions; run corrected Java, Objective-C and wrapper positive and negative controls.
- [x] 2.2 Verify through local CLI, including cold/warm publication and focused semantic mutation controls.
- [ ] 2.3 Independent read-only review and final acceptance. Do not archive before validation.

## Scenario-to-evidence map
- Explicit sender/known callback and explicit sender/wrapper: `crates/indexer/tests/rn_events.rs::registered_senders_resolve_only_possible_callback_or_subscription_and_refresh` (cold, warm, no retained source, invalidate registration).
- Negative controls: `unresolved_sdk_handle_event_receiver_and_cross_package_do_not_bind`, `destructured_callback_writes_do_not_steal_an_adjacent_subscription`, and `ambiguous_provider_unmodelled_class_scope_or_high_fanout_is_not_a_proof`.
- Three unchanged vendor cases: `three_unmodified_spannercg_fixtures_remain_unbound`; three CLIs, distinct raw/authored inputs and graph hashes at `verification/rn_events/observed.json`.
- Four compiling scoped mutant checks: `verification/rn_events/mutate.py`; a build failure is never counted as a kill.

Local source commit: `2f0a403`; shared derived-cache epoch `.40` in `1d543ae`. Independent read-only code review passed; do not archive this change before the release-level acceptance gate.
