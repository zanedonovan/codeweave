# Qualify source-anchored PHP shutdown callback values

## Why

The graph already knows exact admissible magic-directory PHP imports and the raw global string callback observation. An explicitly loaded shutdown handler is a useful source-navigation link, not proof the shutdown callback ran.

## What changes

Extend the existing narrow source-anchored PHP callback lane to accept an exact direct first-statement global register_shutdown_function with one literal, zero-argument explicitly void caller and matching zero-argument explicitly void handler in the distinct anchored require_once target. Preserve the existing usort callback profile and independent import evidence, raw observations, policy settings and SCIP authority. No original case credit or PHP runtime qualification.
