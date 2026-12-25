## 1. Specification and baseline

- [x] Strictly validate the change; record actual old CLI capability and original-source identities separately from native synthetic profile controls.

## 2. Implementation

- [x] Add explicit dry-run-first Antigravity profile commands; reuse fixed discovery/held-file and exact managed entry logic, prevalidate complete two-file plans and suppress sensitive config output.
- [x] Reuse confined atomic file transactions with deterministic cooperative locking, marker/file/parent rechecks, preferred-first install, both-file uninstall, truthful nonzero partial result and safe rerun.

## 3. Verification

- [x] Run focused locked Rust tests and actual CLI synthetic profile positives and negatives, including sibling preservation, no-op/preview, missing parents, conflicts, unsafe paths, changed marker/file and lock boundaries.
- [x] Run actual first-success/second-failure and recovery controls, inspect exact files and results; compile selected relevant mutations, require named failures and restored-source passes.
- [x] Obtain independent read-only review, applicable strict validation and reproducible evidence; do not claim foreign-ID original parity or cross-file atomicity.
