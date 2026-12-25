## Why
A hosted workspace coverage run produced real line and branch counters but the evidence gate stopped on three unmeasured production source paths. Two are declaration-only files whose reviewed bytes changed; the third contains fallback code inactive on the measured Unix target. Several already existing operational controls also run outside the workspace coverage collection.

## What Changes
Bind absent-source classification to exact reviewed bytes and actual explicit target facts, preserving all reported omissions. Reject missing workspace executable artefacts instead of silently omitting them. Reuse existing confined operational controls with the same instrumented executable and LLVM profile collection; retain actual failures and coverage counters.

## Capabilities

### Modified Capabilities
- quality-parity: distinguish target-scoped coverage evidence from fabricated or missing counter credit.

## Impact
Coverage measurement, evidence validation, focused verification tests and operational test harnesses. No production hook behavior, provider execution, parity denominator, stable release policy or numeric coverage threshold change.
