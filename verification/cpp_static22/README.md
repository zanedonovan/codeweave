# Qualified C++ static call

`control.py CLI PINNED_UPSTREAM OUTPUT` reads the three literal files from resolution.test.ts:2809. The original source itself is unchanged. GCC compiles both translation units; a relocatable link consumes the exact undefined symbol emitted for the caller. Libclang independently resolves the call and definition to the same USR. Adding an `int` overload switches the compiler's USR and removes the heuristic edge. Removing the included header also retracts it; restoring the files brings it back on the same local archive. No compiled fixture code executes.

This is source evidence for a restricted public static member and simple aggregates, not general C++ overload resolution. Explicit compilation database entries for either translation unit are outside this heuristic; SCIP input wins. This control does not add an original test site; the actual unchanged body is counted once in `verification/explicit_imports22`.
