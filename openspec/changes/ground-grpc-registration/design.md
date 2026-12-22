## Approach

Use the parsed Go CST with actual package names, source directory, nearest indexed go.mod identity and import paths. Match actual generated registrar structure: explicit service interface parameter, grpc service registration against a descriptor, descriptor RPC metadata and handler dispatch where provable. Require a concrete application registration site with a known gRPC registrar and a concrete server instance plus matching implementation method signature/receiver. Descriptor or stub names alone never establish an implementation.

The resulting noncall navigation relationship joins a source-published generated RPC declaration/handler to a compatible registered implementation with the registration location and relevant identity. No synthetic source row should impersonate a compiler fact. Do not equate that binding with runtime success or with multiple registrations executing simultaneously. Suppress ambiguous packages, methods, services, markers and compiler-owned source, and retain sufficient provenance to explain why an edge exists.

## Alternatives and exclusions

Creating direct fallback→method calls (as in the original heuristic) contradicts fallback bodies. Comparing only a method subset loses nominal package/message type identity. Dynamic DI, stream variants, generated adapters not verified here, cross-module replacements, reflection, and runtime request/transport behavior are out of scope. Use an actual pinned generated sample and a real Go compiler offline after preparing fixture dependencies when available. Run no project hooks or external services during normal indexing.
