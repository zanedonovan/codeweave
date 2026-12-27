## Evidence

The original's `__tests__/kernel-tsjs-parity.test.ts` at `0be8aa41994daa80a3f2262bed4c6ff12dc4494b` names five real TypeScript sources and exercises the sixth `kernel/index.ts`. The full pinned MIT license and original test are preserved; all six source bytes are independently SHA-256-pinned. The root's actual guarded original JS/WASM run disabled the optional native addon (`SPANNERCG_KERNEL=0`) and extracted all six files without extraction errors. The recorded manifest SHA-256 is `4dc0a3504bf250e5adeb7dc271b785dfed4f17767d4e817a3a126779a397b52f`.

## Comparison

The native candidate must parse the identical uncompressed UTF-8 bytes under each exact original relative path via `extract_raw`, never the publication-normalized extractor. The six files are stored using gzip for compactness and decompressed under a pinned byte cap. Expected records are independent of candidate data. Preserve existing reference field normalization only, recursively sort object keys by UTF-8 bytes, sort compact JSON rows by UTF-8 bytes and feed each row with LF into SHA-256. Validate both counts and digests for complete node, edge and unresolved-reference multisets; duplicate records and ordered array elements remain data. A normalization control tests duplicate count/digest behavior and non-UTF16 key ordering.

Each original file is a separate test. Report all three groups before requiring equality; a failure is a raw difference, not a basis for re-recording the original. The actual original recorder can regenerate complete row arrays for diagnosis. No case exclusions are added to the current native oracle and no parser, graph, public output or coverage denominator changes.

## Qualification

Original WASM reference generation and native Rust extraction succeeded for all six exact files (364,723 source bytes). All 18 count/digest pairs matched: 278 nodes, 324 edges and 2,453 unresolved references. The seven native tests passed before and after restoring two compiled mutations: comparator deduplication failed the duplicate control; removal of TypeScript function signatures failed the real loader node digest while edges and references remained equal. Independent read-only review and strict OpenSpec 316/316 passed. A real-source test result cannot be counted as a hosted original declaration or measured line/branch coverage until separate exact measurement proves it.
