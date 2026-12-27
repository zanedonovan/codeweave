## Why

Common React component declarations combine imported memo and forwardRef wrappers around one inline renderer. Existing canonical extraction recognizes the wrappers separately but withholds this nested shape, leaving component consumers and render-body ownership incomplete.

## What changes

- Recognize only the direct single-argument memo of an independently certified single-argument forwardRef with a directly returning inline JSX/null renderer.
- Attribute the real renderer body calls and direct JSX references to the exact canonical component, retaining the existing local/ESM resolution, source scope and compiler-ownership vetoes.

## Impact

A new derivation epoch refreshes published extraction. The raw compatibility walker, historical original #841 unimported-wrapper failure, current denominator and runtime-verification policy do not change. No arbitrary HOC evaluation or release parity assertion.
