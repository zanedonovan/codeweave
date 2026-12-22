## 1. Scope and implementation
- [x] 1.1 Inventory all 34 original sync and 25 workspace cases; preselect complete groups with a native equivalent.
- [x] 1.2 Implement source delta, read-only preview and bounded scope discovery.
- [x] 1.3 Run exact pinned Vitest groups via real index/sync/changes/scope/search/callers; include native rollback and negative cases and independent read-only review.

Local product/test commit `30905a0`; see `verification/sync_workspace/phase10.json` for the working binary digest and complete selected cases. Both engines passed all 47; a combined release-candidate rebuild is distinct. Twelve remaining sync cases are not claimed.
