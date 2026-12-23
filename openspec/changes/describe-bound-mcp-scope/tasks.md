## Acceptance
- [x] Review and check the scoped service/interface, preserving default and explicit tool grants.
- [x] Replay three complete unchanged suites (9 + 6 + 8); distinguish assertion-free failures and original protocol vs native rmcp.
- [x] Verify missing/empty/single/multiple archive and boundary controls through stdio/HTTP, record actual raw statuses.
- [x] Exercise local uninit real missing file vs ENOTDIR without modifying a profile. Obtain independent read-only review and measure selected faults.

Local receipts: [23 source bodies](../../../verification/mcp_scope/original-observed.json), [42 ordered transport/CLI controls](../../../verification/mcp_scope/public-observed.json), [three selected mutations](../../../verification/mcp_scope/mutations.json). Exact OS control: `lifecycle::config::detach_read_errors::missing_leaf_is_unchanged_but_nondirectory_parent_is_an_io_error`. Product read-only reviewed at 07bf9bf. Aggregate frozen coverage, hosted release and whole-product parity are independent gates.
