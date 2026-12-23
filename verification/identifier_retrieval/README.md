# Retrieved definitions, not matching prose

    cargo build --locked -p spannercg --bin codeweave -p cg-core --example identifier_words
    python3 -B verification/identifier_retrieval/original.py ../upstream target/debug/codeweave target/debug/examples/identifier_words /tmp/identifier-bodies.json
    python3 -B verification/identifier_retrieval/public.py target/debug/codeweave /tmp/identifier-api.json
    python3 -B verification/identifier_retrieval/search_compat.py /path/to/previous/codeweave target/debug/codeweave /tmp/identifier-search.json
    python3 -B verification/identifier_retrieval/upgrade.py /path/to/previous/codeweave target/debug/codeweave /tmp/identifier-archive.json

The first verifier requires a clean, built SpannerCG checkout at the pinned revision in its receipt. It runs the complete original **identifier-segments** (16), **field-name-retrieval** (2) and **explore-nl-stopword-collision** (3) Vitest bodies. The sixteen lexical operations delegate to the production Rust library; the other five index the actual original files and return unmodified text from a negotiated default stdio session. Default and retained runs are separate; an additional run does not create another original test.

On the working Linux build: reference **21/21**, Codeweave **18/21** in each lane. The three remaining original assertions parse upstream Markdown headings; Codeweave returns JSON. The recorded typed answers for those same fixtures show that a question about upgrading ranked src/upgrade/updater.ts above the unrelated check(); the bag "check drain fire" chose src/db/valve.ts. The public-observed receipt tests scoped identities and source disposition on a separate fixture with path, kind, Unicode, plural, filler and cross-repository decoys. Neither suite establishes whole-project parity or token savings.

The provisional search receipt is a historical failed control, not a shipping result: replacing the previous FTS stream with only twelve segments lost the last name segment of a real 19-part declaration for the public query command. The repaired writer keeps the prior postings/positions and appends only missing normalized units; the repaired and upgrade receipts check unchanged old reads and an actual edit-and-sync. Old FTS rows are not silently backfilled by a read. No general lemmatizer, semantic embedding search, background dictionary heal or new MCP permission is implied.
