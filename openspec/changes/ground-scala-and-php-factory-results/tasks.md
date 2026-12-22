## 1. Scope, evidence and acceptance
- [x] Record pinned original baseline: 2/6 pass native in the two groups; reference 6/6 in verification/resolution_bodies/phase8.json.
- [x] Source + tests `c3e5b96`, 4/4 indexer integration tests including true case construction, package shadow, warm edits and SCIP. `verification/scala_php_factory/mutations.json`: all 6 selected mutants killed by genuine assertions; implementation independently read-only reviewed.
- [x] `verification/scala_php_factory/observed.json`: 6/6 original and 5/6 native; line 4157 remains strictly red. `compiler-observed.json` in the same directory: unchanged source fails Scala 2.13.16 and succeeds in 3.3.8; corrected true case class succeeds on both.
- [ ] Obtain independent final-product acceptance before archive.
