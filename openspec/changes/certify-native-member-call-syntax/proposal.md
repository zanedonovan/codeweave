## Why
Four unchanged resolution tests abort before making an assertion because the pinned grammars reject source-language member syntax. A recovered parse is not a resolved call or an observed execution.
## What Changes
Certify explicit C++ member syntax for two operator spellings, and the empty Kotlin member-block form in a single-line class. Link a call only when the receiver and target are independently evidenced. Record parser admission, exact resolution and remaining disagreements separately.
## Capabilities
### Modified Capabilities
- `graph-semantics`: bounded recovery, typed member identity and observable abstention.
## Impact
Local C++ and Kotlin parser and resolver, raw/derived cache versions and the existing paired resolution test matrix. No compiler service, new dependency or network.
