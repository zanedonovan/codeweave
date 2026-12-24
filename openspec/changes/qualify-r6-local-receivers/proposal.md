## Why

The accepted .70 fixed local-receiver cohort passes 27 of 32 original invocations. The genuine R case (resolution.test.ts:1970, cases[15] beginning at 1963) declares its R6 class generator and public method in source, constructs a local instance with the exact generator, and invokes that member. Raw class/method syntax is already extracted, but that real receiver-bound call is missing.

## What Changes

Qualify a bounded, ordinary, source-local R6 generator-to-instance-to-public-member candidate using actual R syntax, explicit package-qualified provider identity and exact graph anchors. Preserve raw extraction and the fixed original denominator. Test actual R/R6 behavior from authenticated runtime packages, source negatives and warm/fresh publication. No dynamic runtime graph or broad name-based method guess.
