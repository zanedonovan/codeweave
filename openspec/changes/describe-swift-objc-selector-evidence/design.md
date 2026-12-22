## Context
The pinned helper enumerates candidate spellings. Its resolver tests supply a mocked global name index without caller source, receiver types, import visibility or a matched ABI. Four original positive results in that setting are not proof of actual interop calls.
## Decisions
1. Keep spelling-only queries distinct from declaration evidence. An exact attached Swift modifier and structurally anchored declaration can yield a possible Objective-C spelling. No comment, string or attribute on another member can authorize it.
2. Enforce fail-closed budgets, valid identifiers, complete selectors, mutability, source identity and a clean tree. Preserve source/column/ownership and raw walker output. No copied arbitrary text or runtime verification claim.
3. No new cross-language edge without an explicit receiver, exact signed target and target/import membership evidence. Mock-only global candidates must stay unresolved. Document unsupported import/build/runtime cases rather than substituting a name matcher.
4. Distinguish exact original whole-helper bodies, mock-resolver observations, actual indexed source controls and reporter/coverage denominators.
