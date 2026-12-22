# What a Go gRPC registration edge means

A generated fallback returning “unimplemented” is **not** the caller of a keeper method, even if both methods have the same spelling. A `registered_implementation` edge instead joins the generated unary dispatch adapter to a concrete implementation selected by an explicit application registration. It is returned by `impact`, not by `callers`. It is static possible navigation, not a claim that the factory runs, the whole project compiles, or a request arrived.

## Grounded sample and controls

The synthetic, three-package Go project in `crates/indexer/tests/fixtures/grpc_registration` registers `&keeper.Server{}` with `bankpb.RegisterMsgServer` on a fresh `grpc.NewServer()`. The proto, app, and keeper were written for this test. The message and service Go files are real checked-in output, not hand-written stand-ins: `protoc 28.3`, `protoc-gen-go v1.35.2`, `protoc-gen-go-grpc 1.5.1`. The latter two generators' licenses are adjacent to the fixture; the two one-file/two-file original mocks in `grpc_registration_raw` come from pinned MIT Codeweave `__tests__/frameworks-integration.test.ts`.

The two adapters each point to the like-named method in `keeper/server.go`, with `synthesizedBy: go-grpc-registration` and `registeredAt: app/register.go:11`. Go's real grpc v1.66.2 HTTP/2 server, an in-memory recorder and protobuf decoder separately verified the behavior of **this fixture** without opening a socket:

| Case | Typed edges (Rust) | Direct fallback→keeper calls (Rust / original) | Actual Send, MultiSend |
| --- | ---: | ---: | --- |
| Literal upstream mock | 0 | 0 / 2 | Not executable as a module |
| Real generated fixture, registered | 2 | 0 / 2 | `single:receipt`, `multi:receipt` |
| Remove only registration and unused imports | 0 | 0 / 2 | Both gRPC Unimplemented |
| Imported mutable ServiceDesc loses its Methods in init | 0 | 0 / 2 | Both gRPC Unimplemented |

The option to prove a service via its generated initializer alone would be unsound: the exported Go value and its Methods slice can escape. Any additional observed source mention of the descriptor within the indexed Go module (including a harmless read) conservatively disables the inferred relations. This does not account for out-of-corpus consumers, reflection or dynamic mutation from outside the module. Compiler-owned source blocks supplementation. The implementation is intentionally limited to the exact authenticated unary registrar/adapter AST shapes here, a direct same-module import, an unambiguous three-statement server factory, and compatible non-generic request/response methods. No static deployment registration, foreign-module bodies, streaming, DI, replacement, vendor or go.work semantics are inferred.

## Reproduce

```sh
cargo test --locked --offline -p cg-indexer --test grpc_registration
# Optional independent fixtures: prepare the pinned built original checkout and
# the indicated official Go/protoc tools. Populate the module cache once by
# running go mod download in the fixture; observe.py verifies runtime offline.
python verification/grpc_registration/observe.py ../upstream \
    --baseline /path/to/1d543ae-cli --binary /path/to/codeweave --output /tmp/grpc-observed.json
python verification/grpc_registration/mutate.py --root . --target /path/to/cargo-test-target --output /tmp/grpc-mutants.json
```

`observe.py` verifies both literal fixtures against original test bytes, regenerates BOTH checked-in Go files byte-for-byte, indexes all five datasets with all three binaries, checks public impact/callers paths, and executes the real Go test for all three compiling variants with `GOPROXY=off`. See `observed.json` for hashes and complete natural endpoint ranges. `witness_test.go` is separate from the indexed data. No external server or production project is executed.
