## Decision
Extend the existing candidate workflow with a coverage-only branch pattern. Its only runnable job is the existing coverage job; native and Brew matrices are explicitly excluded on this push route, and their dependent archive verification remains skipped. The other strict jobs remain manual-only. Do not copy coverage implementation into another workflow.

The existing job checks the exact checked-out SHA and pinned upstream revision, uses Rust 1.100.1 with matching LLVM, runs the locked workspace, verifies the measured Rust inventory and applies the unrounded 100% line/branch gate. Upload measured counters even when the numeric gate fails. A failed, cancelled or missing measurement is not a successful diagnostic; a completed report with uncovered lines/branches is measurement evidence, not release acceptance.

Keep the existing read-only default permissions, dispatch inputs, tag routing, draft conditions and dependencies, and stable promotion workflow unchanged. A coverage-only run can neither create a release nor substitute for the complete requirements of an authorized tagged draft.

## Local acceptance

The branch/event routing matrix, strict coverage evidence guards, and tracked fixture preflight pass on the complete checkout. Hosted coverage is deliberately pending until the exact diagnostic branch is run; its outcome will not be inferred from these local checks.
