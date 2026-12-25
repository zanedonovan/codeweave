## Design

Use the existing synthetic input bytes, not rewritten tests or substituted expected graph facts. Require relative fixture targets to remain within the repository, be tracked in the checkout, and materialize as regular files. Inspect literal Rust includes and the one existing explicit fixture macro; generated build outputs are not source fixtures. The preflight must fail on an absent or untracked target rather than silently accepting a local decoy.

A successful fixture preflight establishes source completeness for these inputs, not successful compilation, native runtime tests, coverage, or functional parity. Validate the existing test against a clean complete checkout and separately retain hosted CI outcomes.

## Acceptance

The prior complete public checkout failed to compile `native_mobile` because the three RN fixture paths were absent. Restored source inputs are byte-identical to their original authored fixtures. The focused locked native suite compiles and passes 13 existing tests; the preflight and routing controls pass. Full hosted workspace and Brew acceptance remain separate.
