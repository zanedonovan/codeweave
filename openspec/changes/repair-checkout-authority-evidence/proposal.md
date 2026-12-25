## Why

The checkout authority verification was still slicing an inline safe-root function after it became a complete module. Checkout binding now also calls the shared indexer identity implementation. The old isolated crate and two obsolete mutation anchors cannot qualify the current code.

## What Changes

- Move the shared production checkout identity function unchanged to a dedicated module with the same public and internal re-export.
- Compile the three exact production checkout authority modules and the exact named tests in the isolated harness; bind all current source and re-export wiring.
- Target the three selected faults at their current guard locations without changing their named tests, historical receipts, or required actual mutation kills.
