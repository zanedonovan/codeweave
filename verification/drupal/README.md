# Drupal route evidence
The Rust SDK and reference lanes run all 30 unchanged bodies in `__tests__/drupal.test.ts` from `0be8aa41994daa80a3f2262bed4c6ff12dc4494b`. There are 52 original static expectation sites, not 52 independent projects. The SDK's hook names, path-based fallback and Composer dependency detection are syntax indicators. They do not prove a running module or installed package.

Three original positive lookups (402, 448, 493) supply handwritten short-name graph records but no files. The Rust source-backed resolver cannot certify that method, form class or service mapping and returns no edge. The original missing-target control (479) passes in both lanes. The real original project body (555) also passes, but only asserts existence of *an* outgoing edge. The independent public CLI + PHP test below checks exact source path, declaration line and actual separate runtime outcome.

## Bounded project behavior
A direct, absolute `defaults._controller: '\Drupal\module\Namespace\Class::method'` in a structural routing map may produce a `references` edge. The named module, conventional source file, PHP namespace and unique, concrete, explicitly public non-static method must match. Only standard `modules/{custom,contrib}` and `core/modules` layouts (with optional `web/`) under their nearest supported Composer project qualify. This conservative implementation supports direct core dependencies and rejects custom autoload/repositories/replace/provide. It does not interpret Composer scripts, solve packages, load Drupal, resolve `service:method`, execute hooks or infer entity handlers. Compiler overlays take priority. YAML aliases, merge/duplicate keys, scalar text, a missing handler and nested unrelated keys are not controller evidence. The indexer never launches PHP or an HTTP server.

## Reproduce
From the repository root, with the pinned upstream already built next to it:
```sh
cargo build --offline --locked -p cg-indexer --example inspect_routes
cargo build --offline --locked -p spannercg --bin codeweave
cargo test --locked --offline -p cg-indexer --test gin_chain
cargo test --locked --offline -p cg-extract --test template_boundaries
python3 verification/drupal/run.py ../upstream target/debug/examples/inspect_routes target/debug/codeweave /tmp/drupal30.json
# Optional Debian amd64 verification only: does not install system packages.
bash verification/drupal/php.sh /tmp/codeweave-php
# Python 3 + PyYAML 6.0.3. Add --baseline /path/to/old-cli to demonstrate the old false route.
python3 verification/drupal/controls.py target/debug/codeweave /tmp/codeweave-php /tmp/drupal-public.json
python3 verification/drupal/mutations.py . target /tmp/drupal-mutations.json
```
The pinned Debian amd64 PHP 8.4.27 and libargon2 archives must match their published SHA-256 values. The user-local helper verifies the official signed release/index and fails if the rolling mirror no longer offers the pinned build; the same pinned archives may be obtained independently from Debian Snapshot. The verifier compares the actual unpacked executable/library against the authenticated archive bytes before invocation. PHP runs with `-n` on this fixture alone; reflection and one method invocation are not proof of Drupal HTTP or container registration.
