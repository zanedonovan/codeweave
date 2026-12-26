## Why

The actual Linux QA run built, tested and packed the executable, but the strict producer refused Cargo's linked build output. The QA artifact fence is correct; the build-output alias must not become the artifact identity.

## What Changes

Test and pack a fresh byte-identical single-link executable in an isolated runner directory for explicit fast Linux QA. Keep the existing strict producer and consumer artifact checks and the ordinary four-target release path.

## Impact

Quality infrastructure only. No product behavior or release qualification changes.
