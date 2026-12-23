## Why
A source-local class method is absent from callers when the receiver is a const local initialized by that class, or is explicitly annotated with that class; a different type's namesake is not evidence.
## What Changes
Support bounded ordinary JS/TS class declaration navigation and audit the pinned receiver and real same-name projects. No runtime monitoring or TypeScript compiler dependency in the shipped binary.
## Impact
Local full graph and selective certified ordinary-module replay. Unhandled inputs are explicit, not disguised as matches.
