# Gin registration and grouped routes

Given a canonical Gin import (including an alias), a statically typed engine/group or direct `gin.New()` / `gin.Default()`, Codeweave indexes literal route registrations. Named terminal handlers must have an unambiguous `func(*gin.Context)` signature in the same Go module and an import-backed identity. Nested named groups with known literal prefixes produce joined paths. A `*gin.RouterGroup` parameter has an unknown mount point: its route retains the declared suffix and `pathPrefixKnown: false`. These are declarations, not live service inventory.

If the checked-out module actually includes the qualifying named `(*Context).Next` handler-chain dispatcher, middleware and named route callbacks can also have heuristic call edges from it. A package-local Gin-shaped source implementation is accepted only with the checked declarations for `HandlerFunc`, `HandlersChain`, `Context`, `Engine`, receiver methods, and the indexed callback invocation. Each edge preserves a registration site, argument position, and method. Repeated registrations of the same target are represented by one candidate, **not** per-request execution order. No dispatcher is fabricated for an application with an external Gin dependency.

The pinned source fixture has a no-op `GET` and no assignment to `Context.handlers`. Its three `Next` candidates describe source registrations, not demonstrated calls. Unknown constructors, unresolved function values/closures, shadowed names, ambiguous declarations, test-only packages, and unproven bindings across adjacent Go modules are excluded. This does not evaluate build tags, `go.work`, module replacements or runtime router configuration.

Reproduce from the workspace root with a built pinned reference and Codeweave:
```sh
cargo test --locked -p cg-indexer --test gin_chain
python3 crates/indexer/verification/gin_probe.py --upstream ../upstream \
  --binary target/debug/codeweave --output /tmp/gin-comparison.json
python3 crates/indexer/verification/gin_mutation.py --root . --target target \
  --output /tmp/gin-mutations.json
```

[Paired fixture results](gin-probe.json) and [selected mutation results](gin-mutations.json) are bounded evidence for these cases, not a general recall or precision estimate.

[Official Gin v1.10.1 source smoke test](gin-vendor.json): all non-test Go source from the [pinned module](https://github.com/gin-gonic/gin/tree/b5af7796535d97d9c7af42539af01d787fcb3b4d) plus a synthetic grouped-route app **inside that same module**. The real `context.go:182` dispatcher exposed the two registered callbacks, and the route referenced only its terminal handler. No server or network traffic was run. To reproduce, pass the official [Go module archive](https://proxy.golang.org/github.com/gin-gonic/gin/@v/v1.10.1.zip) to `gin_vendor_probe.py --archive FILE --binary target/debug/codeweave --output /tmp/gin-vendor.json`. The probe checks the archive digest before indexing.
