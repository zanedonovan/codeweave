## Decision

The optional runner accepts an explicit authenticated Node executable and canonical upstream checkout. It checks the supported Linux x64 Vitest and esbuild package/source/executable pins. Its sole argv addition is a preload; original CLI suffix, cwd, environment (except the exclusive lifecycle receipt), test source, config and assertions are preserved. Unsupported platforms, revisions, binaries, overrides or receipt ambiguity fail closed.

The preload activates only in the pinned Vitest main CLI run. It observes the exact esbuild service spawn without changing the returned child, waits until natural shutdown, refs that actual child, calls its already loaded public stop API, and waits for both exit and close. It never forces or rewrites the process exit code. The receipt binds the service to its actual direct parent and preserves monotonic event ordering.

The portable lane accepts an explicit optional Vitest runner callback. Existing callers still use subprocess.run; no implicit global monkeypatch or cleanup opt-in. The callback's external executor must attest its actual direct leader, drain, guard and adopted-child census. An exact lifecycle receipt is necessary, not sufficient, for strict ownership. Any unknown adoption remains a rejection even if its exit is zero.

## Evidence

Pure harness tests cover invocation fidelity, missing or ambiguous receipt, wrong parent, status or time order, unsupported pins and unknown adoption. Genuine synthetic TS pass/fail controls and an unrelated finite orphan exercise actual process boundaries. A subsequent pinned original/native profile must use the new runner against the same assertion bodies, and separately report actual reference and native outcomes. Historical receipt hashes are not updated or reused as evidence for the changed harness.
