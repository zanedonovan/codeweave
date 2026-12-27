# CLI entrypoints and MCP startup

Five complete Vitest suites from SpannerCG commit `0be8aa41994daa80a3f2262bed4c6ff12dc4494b`. Both sides run all original bodies and assertions under disposable HOME, XDG and temp roots. The reference invokes its built JS executable. The native lane replaces only the executable and the explicit CodeGraph setup API. Actual process arguments (including placement of flags), stdio frames, environment, exits and output are not rewritten. Both lanes read the real original package.json version. The native expectation is **not** substituted into an upstream assertion.

| Original suite | Static declarations | Runtime rows | Upstream passed | Codeweave passed |
|---|---:|---:|---:|---:|
| cli-repo-flag | 2 | 14 | 14 | 0 |
| cli-version | 5 | 9 | 9 | 1 |
| cli-no-color | 6 | 6 | 6 | 4 |
| mcp-initialize | 3 | 3 | 3 | 1 |
| mcp-roots | 3 | 3 | 3 | 0 |
| **Total** | **19** | **35** | **35** | **6** |

The 41 static assertion sites reached 78 assertions on the reference. The prior .65 binary reached 48 and passed 5; the candidate reached 54 and passed 6. Only cli-no-color:111 changed literal outcome, verifying the accepted trailing no-color flag. Three candidate cases failed before their first assertion; these are failures, not missing coverage or skips.

## All 29 remaining raw differences

- **14 repository selection:** seven help checks require the literal words “shared instance”; seven failure paths require Spanner setup guidance. Native help/diagnostics instead describe its SQLite archive and repo selector; errors are nonzero and do not create missing archives.
- **8 CLI identity/onboarding:** five version spellings yield the actual native `codeweave 0.1.0`, not bare reference `0.1.19`; help is branded Codeweave, native serve is discoverable, and trailing `index -v` is an unsupported subcommand option rather than automatic onboarding. It does **not** print a version or initialize a graph.
- **2 color:** forced color via environment never emits ANSI in structured results; explicit `--color` is unsupported. Requesting `--no-color` is supported. A failed first command in the upstream paired-flag body is not credit for its second assertion.
- **2 startup:** no watcher-ready log is produced, and the unchanged resources/prompts case omits the initialized notification and expects unsupported inventory instead of the SDK's observed `-32601`. The latter observed failure is on resources, before a successful empty prompts result is established. The fast initialize test passes.
- **3 roots:** the server does not solicit client roots to select an archive, disclose the searched working directory, or display status from a supplied root URI. The native session advertises only the configured tools and can read a genuinely operator-selected archive.

## Reproduce

From the checkout, with a built pinned reference and its locked Node dependencies:

```sh
python3 verification/cli_entrypoints/original.py /path/to/upstream /path/to/codeweave /tmp/entrypoints-raw.json
python3 verification/cli_entrypoints/public.py /path/to/codeweave /tmp/entrypoints-public.json
python3 verification/cli_entrypoints/mutate.py b5cf374 /tmp/entrypoints-mutations.json
```

The raw runner exits successfully when all reference cases complete and reporting is valid, **not** when native has full parity. Its JSON preserves every actual result, full title, origin, counts, executable and source hashes. The 50 separate live checks (23 passed on prior .65, 50 on the candidate) cover native version identity, all seven selectors, two real named repositories, noncreation, forced-color JSON, unbound/bound rmcp with roots metadata and no new grants. Three separately compiled argv mutations were killed by named production-module tests. These are Linux observations; neither full parity, all-platform qualification nor release approval follows.

The working candidate also passed the CLI library (46 tests) and the existing CLI/stdio workflow binary (10 tests), including request negotiation, database noncreation, explicit multi-repository selection and index → read → sync. The original-suite artifact and public-suite artifact bind the same development ELF; the separately frozen aggregate release candidate still needs its own independent replay.

The optional Linux operational coverage lane uses the same assertions with the
owned process receipt enabled:

```sh
python3 verification/cli_entrypoints/public.py /path/to/codeweave /tmp/entrypoints-owned.json --owned
```

The direct receipt binds the candidate binary, package version, exact source
fixture hashes, 50 named checks, and 38 CLI/three ordered MCP process exits. It
requires Linux subreaper/pidfd support, owned completion and actual EOF. The
coverage runner additionally requires one fresh direct LLVM profile per observed
PID. The standalone receipt is not a coverage measurement.
