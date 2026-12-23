# Terraform extraction and navigation evidence

Both upstream and Codeweave passed these 27 unchanged test bodies, **before
and after** the change. The 25 extraction cases use the actual native
single-file API. For the other two, the adapter invokes the native indexer
and queries its published SQLite archive. See the case/file/line tuples and
hashes in `baseline.json` and `observed.json`. This is not a change from
failing to passing 27 tests, nor an additional 27 compiler runs.

The public-CLI comparison in `baseline-controls.json` and `controls.json`
provides the reason to change publication despite that result:

| Observation | Old | Corrected |
|---|---|---|
| A local-looking string in a conditional module-source expression | emitted a local-file reference | no literal source reference |
| A string in a call used as a provider alias | concrete alias | no default or alias manufactured |
| Unrelated registry module or local folder named remote-state | links to another component’s output | no adapter edge |
| Sole matching output is outside the configured checkout layout | links to it | no adapter edge |
| Same-line empty module followed by a sourced module | borrowed the second source for the empty module | no scope is borrowed |
| Exact known adapter, static component and unique output in its layout | possible source link | still a link, explicitly not verified state |

Config edits, source removal/restoration, conflicting outputs, an
overridable component default, and several paths with the same leaf name are
tested. Each CLI update is compared with a new independent archive; neither
stores source text. The native tests also check same-line declaration
ambiguity, protected source scopes, dynamic expressions, duplicate fields,
and path boundaries. Absence of a modeled provider alias is not a statement
about whether a Terraform-compatible runtime accepts the overall file.

```sh
python verification/terraform_declarations/run.py ../upstream target/debug/codeweave \
  target/debug/examples/c_family_probe target/debug/examples/graph_query_probe /tmp/tf-raw.json
python verification/terraform_declarations/controls.py target/debug/codeweave /tmp/tf-controls.json
cargo test --locked -p cg-indexer --lib iac_links::
python verification/terraform_declarations/mutate.py /tmp/tf-selected-mutants.json
```

The previous Rust release remains a valid comparison (pass `--legacy` to
the controls). Three selected faults are compiled separately by rustc, and
must cause the relevant assertion to fail. The independent historical
260-input raw tuple corpus stays at 245 exact matches, 15 unchanged signed
discrepancies. We did not run Terraform, OpenTofu, a provider, a backend,
an initializer or planner; no state, credentials or registry lookup was
needed. The parser-level list is not a separate compiler or deployment proof. In
particular, the upstream integration's reference from a nested directory to
an ancestor's provider alias is a navigation heuristic. Its fixture does not
demonstrate that a module call supplied that provider; raw success is not
proof that Terraform would use it.
