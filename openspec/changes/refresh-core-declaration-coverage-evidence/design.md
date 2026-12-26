## Exact reviewed bytes

The core module root's prior SHA256 was `778b85820342c6c68196607efdb5629d6d553ee887e8ec883a9ed2bc601c0337`; its current SHA256 is `0c167d0ef3126cab122eb2be0ea77596e88843d23e49841305dd9fa53d629c0f`. Removing exactly the newly added `mod verified_navigation;` line reproduces the previous digest, proving no executable-body change in this file. The implementation is a distinct tracked production Rust file and is not on an exception list. The executable bodies in that file require their own LLVM counters.

## Verification

Keep the existing exact-byte declaration test, including its appended executable-body refusal. Add a complete synthetic inventory check that admits only the reviewed module root, then rejects absence of the real tracked implementation despite the otherwise complete inventory. Restoring the previous root digest must fail the exact-current-root check. The new production counters remain unmeasured until actual hosted coverage completes; neither declaration bytes nor missing executable counters are credited as hit lines.
