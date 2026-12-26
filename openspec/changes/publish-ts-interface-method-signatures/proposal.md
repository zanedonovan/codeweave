## Why
Native indexing currently records declared TypeScript interfaces, their implementation edges and executable methods, but not ordinary bodyless interface method declarations. This prevents exact navigation to an interface contract independently of runtime dispatch.

## What changes
Publish a bounded native-only direct named method signature for plain explicitly exported top-level TypeScript/TSX interfaces. Retain the original extraction oracle, type-reference ownership and executable identities. Do not infer invocation edges, implementing members, or runtime classes from declaration presence. Do not claim completeness of merged or augmented module contracts. Refresh old cached derivations.
