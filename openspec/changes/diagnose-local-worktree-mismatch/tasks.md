- [x] Implement bounded native topology and CLI worktree-check.
- [x] Bind local stdio notices to the exact selected checkout/SQL snapshot; no remote filesystem reads.
- [x] Replay unchanged worktree-detection.test.ts lines 74/81/86/92/96/102/108, 157/167/173/181, 254, 334/343/349/358; record raw outcome and source hashes.
- [x] Test malformed topology, no writes, branch-content and reselection controls, and local-only notices. Source received independent read-only review.
- [ ] Independent whole-product replay after the phase freezes.

Source 57e534e. Exact-body and process receipts: verification/worktree_bodies/{observed-linux,controls-linux}.json.
