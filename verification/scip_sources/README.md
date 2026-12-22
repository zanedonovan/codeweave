# Sourcegraph/SCIP interoperability: two independent producers

The checked-in Go and Python snippets are original synthetic QA data. The **indexes are real**: the pinned producers run on local files in fresh temporary directories; no fabricated protobufs, hosted Sourcegraph, Google services, checkout of a customer repository, or uploads. The Rust executable only *reads* optional SCIP artifacts and publishes its own SQLite graph. The test scripts and fixtures are covered by this repository’s license. No third-party indexer, generated binding or third-party source is included.

## Reproduce

Build the binary as described in the project README. Obtain [scip-go v0.2.10 (Apache-2.0)](https://github.com/scip-code/scip-go/releases/tag/v0.2.10) and the [Go SDK](https://go.dev/dl/) separately. The official v0.2.10 Linux amd64 archive SHA-256 is `880cc963e16bdf0e38fe624b8ed278eeddce32efd81056375a00dc1b6a0cfc93`; verify the archive before extraction. Our run used Go 1.27.5. For Python, install the pinned [scip-python](https://github.com/sourcegraph/scip-python) npm producer (MIT, Pyright-based) in a temporary directory, not in the project. Python's checker is a Node program; neither producer is a Codeweave runtime dependency.

```sh
# Assumes go, scip-go, node, npm and python3 are on PATH.
W=$(mktemp -d)
npm install --prefix "$W/tool" --ignore-scripts --no-audit --no-fund @sourcegraph/scip-python@0.6.8
python3 verification/scip_sources/verify.py target/debug/spannercg \
  --go-emitter "$(command -v scip-go)" \
  --python-emitter "$W/tool/node_modules/.bin/scip-python"
```

Either producer flag can be used alone. Only tool provisioning above needs Internet. Verification uses a local Go module `replace`, disables Go proxies, telemetry and automatic SDK download, and supplies an empty Python package environment. It does not publish to any remote or start a server. Generated indexes may contain local paths, snippets and documentation; they are ephemeral and intentionally not included. [Executed results](observed.json).

| Question | Actual control |
|---|---|
| Can an independently published Go consumer call a supplier? | Two local modules; query consumer before publishing supplier and reject wrong-version `v1.2.4`, then publish exact `v1.2.3`. Both snapshots appear on lookup. |
| Is the reverse graph useful? | After removing both checkouts, supplier's incoming graph has one caller and one separate bare function reference. |
| Does same symbol text in a second repository pick an arbitrary fork? | Publishing an identical supplier package/version under a second repository suppresses the ambiguous cross-repo edge. This intentionally trades recall for precision. |
| Is code retained implicitly? | Consumer explicitly opted into source, supplier did not. After moving checkouts, only consumer returns source. Names, signatures and paths remain metadata, not a secrecy boundary. |
| Does Python need a hosted service? | A real scip-python index of two files joins `cart.checkout` to `ledger.settle_invoice` while a returned function object stays a reference. This is cross-file; **not** a Python cross-repository claim. |
| Does every static call become a `calls` edge? | The probe asserts `Identity[int](1)`, `Scalar /* note */ (1)`, `(Scalar)(1)` and the negative control `return Scalar` separately. The first three now resolve to calls; returning the function is a reference. Inspect `syntax_observations`. No benchmark or completeness claim. |

## What to adopt, and what not to

[SCIP schema at e5c437b4](https://github.com/scip-code/scip/blob/e5c437b4f6488f71e99c90a72e4e401aff700daa/scip.proto) compared with this repository’s [wire projection](../../crates/indexer/src/wire.rs) and [overlay](../../crates/indexer/src/overlay.rs):

* **Reuse identities, not a hosted graph.** For cross-repo joins use the producer's full raw symbol (scheme, package manager, package, version, descriptors); never just its short name. Document-local identifiers cannot safely participate in a global join. A project may need explicit package name/version and deterministic index builds in CI.
* **Treat positions as typed protocol data.** Official occurrences support legacy packed 3/4-integer ranges or typed tags 8/9 (typed wins), half-open ranges, zero-based indices, and per-document UTF-8/16/32 position units. The Rust projection handles these fields; on an unspecified encoding, non-ASCII lines are conservatively skipped. Source text encoding in index metadata is *not* this position unit. This importer reads UTF-8 source only, not the entire format.
* **A reference is not an invocation.** The protocol has definition/import/read/write/generated/test/forward-declaration roles, but there is no “called here” flag. A compiler identity determines *which symbol*, not *what that expression does*. Distinguish references, imports and AST-confirmed invocation. Thrown-away coverage can look like “no impact”; absence of an edge is not a safety guarantee.
* **Skip unneeded bytes deliberately.** This is a read-only projection, not a full SCIP round-tripper. It omits hovers/docs, external documentation-only symbols, diagnostics, signature/occurrence enclosing ranges and most relationship roles. It decodes the implementation flag, but cannot infer every language's inheritance semantics from that boolean. Namespace/macro/parameter descriptors and document-local symbols are not generally represented as independent graph entities. Source hashes and per-document evidence matter: a symbol ID or matching filename alone does not establish that an artifact describes this exact checkout; bind CI indexes to the source revision (especially first import without embedded text).
* **Use official bindings as an oracle before swapping runtime crates.** The [official Rust bindings (Apache-2.0)](https://github.com/scip-code/scip/tree/e5c437b4f6488f71e99c90a72e4e401aff700daa/bindings/rust) include generated messages, a descriptor parser/formatter and `parse_symbol`; the pinned manifest declares `scip 0.10.0` and `protobuf =3.7.2`, not prost. The current bounded prost projection avoids retaining unused fields/dependencies, but manually parsing display names is a compatibility risk (escaped backticks, overloads, namespaces). Start with an optional dev-only differential test that feeds emitted artifacts and tricky symbol strings to both decoders. Promote well-tested pieces when they fix a concrete divergence; retain corpus limits and default source opt-out. No proprietary Sourcegraph search application or server is required.

These tiny controls show interoperability on specific normal programs; they do not prove accuracy on arbitrary dependencies, dynamic dispatch, generated code, all source encodings or cross-project version conventions.
