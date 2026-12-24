## Why

The fixed original receiver cohort of 32 invocations now passes 29 natively on .71. The remaining actual compiler-valid ordinary Swift case (`resolution.test.ts:1970`, `cases[6]`, origin 1945) uses a direct immutable local class receiver and has no incoming method relation. The exact unchanged source compiles to a `Logger.log` class-method instruction after allocating the `Logger` instance. Existing direct Swift constructor/factory-chain navigation does not imply local receiver binding.

## What Changes

Qualify only a source-anchored immutable local Swift construction followed by a direct member call. Reuse existing ordinary Swift nominal class and method signature checks; add exact owner, call, declaration, project-wide ambiguity and compiler-ownership guards. Preserve immediate-chain and raw extraction semantics. No broad Swift/Objective-C, extension, external-module or runtime graph. Add test-only boundary cases for the existing R6 source-certificate branches, without changing production R behavior or upstream denominator.
