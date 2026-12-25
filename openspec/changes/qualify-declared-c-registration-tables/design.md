## Evidence boundary

The authored C17 fixture has one sibling header with two compatible prototypes, a provider translation unit including that header, and a consumer with the same leading include. The consumer defines a complete local two-field struct and a static fixed array:

```c
struct command { const char *name; void (*proc)(int); };
static struct command table[2] = {
    { "get", handle_get },
    { "set", &handle_set },
};
```

The actual old GCC14.2 strict C17 compiler and linker accepted the authored three files without executing the program. The old native source-free graph had file-owned raw function_ref values at 4:13 and 5:23 (UTF-16, latter after a non-BMP comment), unresolved in publication, with two distinct provider declarations and zero value or call links. Removing the consumer's declaration include or choosing a different same-prototype header likewise gave zero links. The original C630 fixture does not declare its handler and is not qualified.

## Bounded grammar

Stay within the existing clean 128 KiB source cap and 1,024 selected value observation budget. Admit C only with one leading literal quoted sibling .h, one complete standalone local struct, exactly its matching static fixed array and optionally the existing ordinary primitive function definitions. The struct must have two distinct simple field names, in order: const char pointer and a compatible void/int-return primitive function pointer with at most sixteen ordinary int parameters (or exact void prototype). Require explicit decimal extent 1–32 matching the actual row count, each row a two-value ordinary positional initializer: a simple nonempty ASCII label of letters/digits/underscore/hyphen followed by a unique bare identifier or address of an identifier. No additional qualifiers, fields, declarators, designators, inferred layout, casts, expressions or conditional preprocessing are admitted. Ordinary flat array behavior remains unchanged.

For each exact raw file-owned function_ref use the existing shared_definition proof: same dialect, exact header selected by default include visibility in both translation units, exact prototype/definition/slot signature and one unique compatible ordinary definition. Competing definitions, missing or different headers, explicit compiler configuration, ignored sources or headers, SCIP-covered source/header/target, disabled values or unknown shapes abstain. No new extraction or direct-call matching is introduced.

## Publication

Retain the existing c-family-shared-header-callback-value basis, heuristic references edge, fnRef true, exact raw refKey and runtimeVerified false. Do not infer invocation, dispatch, arbitrary C layout or compiler validity. Preserve raw extraction cache. Advance derivation to .89; removing the declaration, source, value-reference authority or changing a typed slot must retract stale references. Test fresh/warm equivalence, unchanged no-op and independent old/new graph and compiler witness.

## Acceptance

Use the exact already compiled and linked authored fixture and existing raw coordinates. Run focused native and public source-free controls, including unsupported layouts, mismatched signatures, size/row mismatch, missing/different/excluded headers, ambiguity, C++ outside scope, SCIP coverage, value policy and repair. Independently review and run strict OpenSpec and a genuine mutation/restoration before accepting. No arbitrary runtime, C++ aggregate, unchanged original L630 or release parity qualification.
