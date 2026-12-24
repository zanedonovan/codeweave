## Why

The frozen .69 replay of the 40 existing CFML bodies passes 31. In the receiver cohort (8 bodies, 15 static assertion sites), the original case at cfml-receiver-inference.test.ts:99 declares two direct literal component factories and calls methods on their returned locals. The native source certificate only recognizes constructor expressions, so this real paired behavior remains missing.

## What Changes

Recognize source-qualified direct component factory initializers in a deliberately bounded bare-CFC script scope, retaining all existing component path, method-owner, visibility and compiler-ownership safeguards. Re-execute the fixed 40-source cohort; do not enlarge its denominator or invent missing mappings, runtime initialization, DI, or dispatch evidence.
