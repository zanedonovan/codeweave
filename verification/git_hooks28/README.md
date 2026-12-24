# Opt-in local Git hooks (phase 28)

Source: independently reviewed local slice `b299af5731f170f773b4fc53195ab42bfef0da7c`,
proposal `enable-bound-git-sync-hooks`. This is a new bounded local capability;
nothing installs hooks automatically. All installations in verification use
private temporary repositories, an isolated HOME and actual local Git. No user
checkout or client configuration is modified.

## Whole original test bodies

Pinned upstream `0be8aa41994daa80a3f2262bed4c6ff12dc4494b`,
`__tests__/git-hooks.test.ts` lines 50, 68, 78, 90, 102, 116 and 129
(seven source declarations, 25 static expectations, seven runtime invocations).
The adapter performs an actual initial native index when a Git repository exists,
then uses the real local install/remove/status CLI. It maps result fields but
does not synthesize hook files, hook bodies, matching marker counts, or expected
return values. Both original and native suites execute the unchanged Vitest
bodies; the reference lane uses the original pinned implementation.

Preflight: reference **7/7**, native **4/7** (33 vs 22 actual assertion calls).
The raw three red cases are retained. The #50 and #78 cases assert the literal
old `spannercg sync` command, and #68 counts the old exact vendor marker. The
new installed hook instead dispatches the bound Codeweave executable, with a
versioned, checked marker and isolated environment. The four remaining whole
bodies pass. These raw differences are not converted to passes.

## Live controls and native tests

Preflight actual copied CLI SHA256
`7f8837a4d8260d7acdb1c867758db3661797c84afb22118263eb661306b131d6`.

Eleven authored controls verified actual Git events (commit, checkout and merge),
bound graph equivalence to an independent fresh index, shell literal paths,
exact existing executable hook bytes/mode and real user hook execution despite
refresh failure, dry-run no edit/lock, idempotent install and refusal of changed
profile, forced SQLite provenance-insert abort with old/fresh reader equality
and recovery by another real Git event, actual busy kernel lease and later
recovery, physically replaced and absent archive no writes, uninstall while
archive missing, linked/foreign-marker/nonexecutable and all-or-nothing
preflight, absent/foreign SQLite installation without creation or byte changes,
external/config/shared-worktree refusal, actual local `.husky`
execution with explicit source retention, and refusal after another checkout
has rebound the same archive/repo. Linux runtime evidence only; no macOS
runtime claim, global hooksPath guarantee, arbitrary hook compatibility or
unobserved freshness promise.

Seven genuine CLI native test cases pass, including checked Git config grammar,
exact shell quote handling, in-flight inode/parent replacement, concurrent
creation, linked input refusal with a regular-file positive, and held lock
identity. The corrected shared group passed 70 library + 4 process cases;
the prior separate stdio fixture failure is retained, not credited as green.

Two selected production filesystem-module substitutions compiled in an isolated
temporary wrapper using the matching read-only locked rlibs. Both actual named
baselines passed, and both actual test runs of the corresponding mutations
failed (rc101): removed exact old-file comparison, and weakened single-link
input check. These are selected mutations, not full mutation coverage.

```sh
python3 verification/git_hooks28/run.py --upstream ../upstream --cli /path/to/codeweave --out observed.json
python3 verification/git_hooks28/controls.py --cli /path/to/codeweave --out controls.json
# After the exact locked native test build, with its normal target present:
python3 verification/git_hooks28/mutate.py --ref b299af5731f170f773b4fc53195ab42bfef0da7c --target target --out mutations.json
```

The reports are digest-bound to input source, verifier transport and actual
binary/dependency artifacts. The owner preflight is distinct from the final
immutable integrated-source replay and independent qualification.

## Frozen integrated product replay

Product `cdbef32eef4b3d0188bad66162bc21d33f9abf7d`, tree
`060e8c5458c47be37f259409135eb1e6f07b5358`, CLI SHA256
`79c66c8eb6a4b9672000a425c7ea1e29327e32ea610b77c3930032ba7d45efdd`.
Actual final `observed.json` and `controls.json` reproduce all preflight
outcomes and per-case matcher counts; only the binary hash changes.
`final-binding.json` binds both observations to the frozen product and
unchanged runner/adapter source. The earlier compiled selected mutation receipt
remains applicable to the byte-identical tested filesystem module, lock and
driver; it is not a new final mutation compilation. Independent integrated
workspace qualification remains separate from this owner replay.
