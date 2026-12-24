# Standalone stdio startup evidence

The pinned original two process cases are replayed unchanged, replacing only the executable identity. Eleven JavaScript helper API declarations remain reference-only. Both the previous measured CLI and the FIFO-only intermediate preflight passed one of two native process tests; the no-input case timed out before its first assertion. The actual Node child descriptor was a Unix stream socket, not a FIFO. The grouped candidate passed both original process tests, four native process tests, actual scoped legacy/latest MCP reads and authenticated bridge controls, and five selected compiling mutations. Named Unix listener and unbound socket creation were denied in this environment before assertions; that native branch is not certified. Full independent product coverage and parity remain separate gates.

```sh
python3 verification/stdio_startup/original.py ../upstream target/debug/codeweave original.json
python3 verification/stdio_startup/controls.py target/debug/codeweave live.json --prior /path/to/previous/codeweave
python3 verification/stdio_startup/mutate.py COMMIT target/debug mutations.json
```

The live controls use disposable local fixture paths, no outside endpoint, and an isolated token. Historical instrumented binaries write profiles to `/dev/null`; no historical profile enters the candidate coverage. `preflight` records actual grouped results, not release certification. Raw local telemetry is withheld.
