## Design

Reuse the held regular-file identity and streaming chunks with an explicit keyword-only empty-log permission. All existing callers keep the strict positive-size default. The owned diagnostic uses the exact observed byte size, hashes both streams under their held descriptor, and reads stdout once for both the hash and semantic processing; stderr remains streaming. Existing bounds, output records, child return code and ownership checks are unchanged.

Compiler identity, Cargo compiler-artifact records and CLI/SDK JSON must still qualify; empty semantic JSON remains a rejection. The P159 rejected artifact and all legacy receipts remain unchanged.
