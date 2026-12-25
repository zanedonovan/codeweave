## Why

The unchanged SpannerCG declaration `cpp-preparse-defusal.test.ts:175` contains a well-shaped `ABSL_FLAG(bool, enable_foo, false, "help");` followed by ordinary C++ and other framework syntax. Actual current extraction rejects the whole file. Isolated probes establish that this flag declaration alone triggers refusal; the other macro forms already preserve the surrounding function.

## What Changes

- Recognize only the bounded, four-argument literal-safe `ABSL_FLAG` declaration at a proved translation-unit declaration boundary.
- Keep ordinary surrounding function `f`, static facts and original source coordinates without generating a flag expansion, phantom member or synthetic symbol.
- Leave unknown macro forms, invalid arguments or scopes, and unrelated syntax errors under existing parser authority.

## Capabilities

- graph-semantics: narrowly qualified source-preserving C++ flag declaration recovery.

## Impact

C++ extraction only. No compiler, macro execution, build integration or general parse-error tolerance. No change to already-working framework statements; other rejected original cases remain separate decisions.
