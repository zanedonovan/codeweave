## 1. Implementation and verification
- [x] Validate the specification before applying production changes.
- [x] Add local and bridge gates with kernel pipe and connected local stream socket tests.
- [x] Verify actual Node/libuv spawned stdin classification and bypass for datagram/TCP sockets. Named Unix listener and unbound socket creation were denied by this environment before assertions; native branch remains uncertified.
- [x] Inventory pinned 13 original declarations: two actual process cases and eleven reference-only helpers.
- [x] Verify actual timeout, delayed input, no remote request, authenticated success, EOF and protocol errors, unchanged grants/direct HTTP.
- [x] Perform independent read-only review and selected mutations (five named compiling faults, all killed).
- [x] Replay on the exact frozen integrated product.
