## 1. Specification and implementation

- [x] Strictly validate the coverage-only diagnostic requirement before changing workflow routing.
- [x] Add the dedicated push branch route and exclude duplicate native and HEAD Brew matrices without changing strict measurement or promotion.

## 2. Verification

- [x] Verify explicit branch/event/input routing and existing strict coverage evidence guards; independently review that no scoped branch can stage or promote a release.
- [ ] Obtain an actual hosted coverage-only run tied to an exact checked-out revision. Record actual measured counters or the failure/absence of a report; do not claim complete coverage or release readiness.
