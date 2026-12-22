## Context

Pinned original: `cloudspannerecosystem/spannercg@0be8aa41994daa80a3f2262bed4c6ff12dc4494b`. Native baseline: previously verified phase-six executable e75ebbb. The same fixture files and Vitest bodies should run on both sides; no expected-answer lookup in the adapter.

## Decisions

1. **Copy complete original test files, not predicted answers.** Select full describe blocks with one filter. Check the original Git revision and SHA-256 of every suite. Both lanes create private temporary homes and projects. Do not execute code from repositories being indexed.
2. **Observe real persisted Rust output.** A TypeScript adapter performs independent `index` and `files` commands and exposes only schema aliases on a read-only SQLite connection for the two original SQL getters. Unused product APIs throw. Native scans necessarily also parse and publish; do not claim identical cache implementation or native TypeScript ABI.
3. **Bound corpus behavior.** Existing opt-in/custom extension, explicit exclude, always-excluded dependency directories and bounded filesystem traversal policies remain in force. Direct children of `res` with standard Android resource types are candidates for default exclusion. Non-resource paths and arbitrary raw assets are not, regardless of `.xml` suffix. Consult the actual baseline before changing scanner or parser.
4. **Separate evidence.** Red/green paired receipts bind a frozen binary, the source test hashes, individual assertion-case names and lane outcomes. Mutations are targeted and reported separately. Operational test failures are not silently recorded as passed or skipped.

## Verification and limits

Seven include cases: Git and non-Git force-inclusion, recursive glob, explicit excludes, nested excluded dependency, built-in node_modules, zero config. Four exclude cases: tracked and ordinary tree, double-star glob, zero config. Two custom-extension cases: mapped symbol and unmapped absence. One Android case: qualified typed resources excluded, Java/raw/plain XML included, mapper has a statement. See the change's tasks for reproduction. A support adapter or test-runner load error is not a product failure.

**Deliberate path-boundary difference.** The original implementation uses a prefix glob (`**/res/<type>*/`), so it can also hide unrelated source such as `res/layoutEngine/source.ts`. Native selection recognizes the exact type or a hyphenated suffix of non-empty ASCII alphanumeric/plus tokens. This is a naming convention, not a full Android qualifier validator or a manifest/platform detector: an unrelated project containing `res/layout` is excluded as well. A root ignore-file negation (for example `!module/res/layout/`) can restore a matching directory; explicit project exclusions remain stronger. Sync reapplies file selection before publication, so removing that override removes the restored files. These boundary controls are native tests, not additional unchanged upstream test bodies.
