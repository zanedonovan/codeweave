## Why

Source-level compatibility claims need original behavioral assertions. File counts or coincidentally similar graph rows do not establish how a project configuration, custom extension, or Android resource directory behaves.

## What Changes

- Run 14 selected upstream Vitest cases unchanged against their original implementation and the Rust CLI's persisted output, with isolated state.
- Close an Android resource-selection gap only if the untouched upstream predicates demonstrate it. Verify co-located ordinary XML, `res/raw`, proper MyBatis extraction, and precedence of project overrides.
- Record a frozen baseline and verified candidate, including original assertion failures. Do not equate this slice with general language, Android, Google backend or cloud API parity.

## Capabilities

- **quality-parity**: exact selected original predicates evaluated through independently backed products.
- **corpus-selection**: classify typed Android resource directories without hiding code outside them.

## Impact

Local scanner, offline test harness, and reproducible receipts; no provider credentials, runtime execution of indexed repositories, new service, wire protocol or storage schema.
