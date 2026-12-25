## Why

Standalone candidate downloads need the same client plugin and service examples as the corresponding HEAD installation without cloning a moving branch. The candidate verifier also needs an exact internal asset inventory before a native package can be staged and exercised.

## What Changes

- Include the exact reviewed client/service manifest and named inert files in each native archive, preserving relative paths.
- Validate all logical archive members, fixed metadata, bounded sizes, source asset bytes, native architecture, checksums and Cargo notice inventory.
- Stage a verified producer archive in a fresh directory and test its actual binary and plugin. Leave stable formula installation for a separate, explicitly blocked qualification step.
