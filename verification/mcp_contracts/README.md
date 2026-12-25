# MCP admission, catalog and bounded responses

From the repository root, against a clean built original checkout at `0be8aa41994daa80a3f2262bed4c6ff12dc4494b` and one absolute Codeweave executable:

```sh
python3 verification/mcp_contracts/original.py ORIGINAL CODEWEAVE original.json
python3 verification/mcp_contracts/public.py CODEWEAVE bounded-graph.json
```

The first runner reuses byte-identical Vitest inputs. Fourteen input-validation sites include one Windows-only case skipped on POSIX and one JS-only 3,000-row backend injection (reference only). Seven allowlist and four annotation bodies complete the 25-site inventory. The master-array/static JS methods correspond to an actual checkout-free Rust SDK catalog, not identical internal APIs; the live catalog explicitly opts into upstream adaptive discovery. The bridge never translates a JSON-RPC error into a tool success/error object. Stricter numeric validation, no required checkout, and protocol errors can therefore yield literal failures. No returned failure text is rewritten to satisfy an assertion.

The second runner persists and counts 3,000 distinct Python definitions, compares bounded CLI and actual MCP responses at 1 and 100, probes the final symbol and typed refusals on one negotiated session. A default repository is not an ACL: explicitly requesting a sibling repository in the same authorized database is supported. A client-supplied path does not give access to a new checkout. Response sizes are JSON bytes, not language-model tokens.

## Native Pi resource lifecycle (optional, Linux)

`pi_resources.py CODEWEAVE PI_PACKAGE_DIR receipt.json` requires the actual `@earendil-works/pi-coding-agent@1.11.0` package (including its resolved dependencies), Node, Python and libseccomp. For the recorded test, npm installed the package from an already-primed scratch cache via `npm install --offline --ignore-scripts --no-audit --no-fund --save-exact @earendil-works/pi-coding-agent@1.11.0` in a separate empty project and HOME. The runner denies external sockets for Pi and its descendants; no model, real config, account or remote MCP is used.

A local package registration points at its source. Fresh Pi resource loaders load distinct extension/skill A and B from that same directory without a reinstall. The probe separately invokes the exact returned descriptor over stdio to check its fixture graph. Removal unregisters the resources and leaves the source files untouched. An in-place local source change is **not** an automatic upgrade from a registry or equivalent to Codex's per-version copy. `pi mcp list` reads separately managed config files; it is not substituted for package/extension discovery. Antigravity was not tested here.

### Current package from matching assets (optional, Linux)

The separate exact-assets mode does not modify the historical A/B fixture. Supply a
trusted local Pi 1.11.0 package with its dependencies, the exact Node executable,
and the intended native binary; no runtime installation or package manager is run.
Use the known SHA-256 values from your trusted build/package receipt, not values
discovered from an unverified download during the check. The asset root may be the
matching source checkout, unpacked matching archive, or staged Homebrew share root.

```sh
python3 -B verification/mcp_contracts/pi_resources.py \
  /absolute/codeweave /absolute/node_modules/@earendil-works/pi-coding-agent receipt.json \
  --exact-assets /absolute/matching-assets --node /absolute/node \
  --binary-sha256 "$CODEWEAVE_SHA256" --node-sha256 "$NODE_SHA256" \
  --pi-cli-sha256 "$PI_CLI_SHA256" --pi-manifest-sha256 "$PI_MANIFEST_SHA256"
```

All manifest-listed assets must match the current source checkout byte-for-byte.
Only those files are staged into a private temporary directory. The actual Pi
CLI registers, lists, and removes that package; its fresh resource loader must
discover the exact read-only Codeweave descriptor and then report it absent.
The literal launcher name is bound to the exact pinned executable by a private
`bin/codeweave` alias, placed first on the isolated PATH and verified before
and after smoke. The independently executed existing stdio smoke uses that alias and matching launch
and must discover Explore and read the controlled fixture. The network-denial
control applies to the actual vendor and smoke processes. It never uses the
operator's profile, logs in, downloads packages, invokes a model, or opens a
vendor session. The trusted installed Pi dependency tree is an explicit input:
the CLI and manifest hashes do not authenticate every transitive dependency.
A matching binary hash alone is not evidence that it was built from the same
source revision. Preserve build provenance separately.

Portable preflight controls (no vendor execution):

```sh
python3 -B -m unittest discover -s verification/mcp_contracts -p test_pi_current.py
```
