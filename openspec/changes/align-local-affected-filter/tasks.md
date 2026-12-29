## 1. Capture the bounded behavior

- [x] Record original and main201 outcomes for identical nested test paths and control patterns.
- [x] Verify explicit local matching and native/API controls with an actual pinned CLI pair, including false-positive upstream substring conventions and an indexed but unreachable orphan.

## 2. Implement and verify

- [x] Keep one guarded ReadView and graph traversal; compile the bounded compatibility matcher once and select it only from the typed local profile.
- [x] Add actual CLI positive, negative, empty/default, ungranted checkout, native-profile and stdin/quiet controls; document operator semantics.
- [x] Pass focused Rust tests and a compiled disabled-compatibility mutation with restoration; record actual receipts in verification/local_affected_filter.
- [x] Final independent read-only review of the recovered product and actual receipts approved.
- [x] Run strict OpenSpec validation and update the English changelog with observed evidence. (Strict 333/333; no global parity claim.)
