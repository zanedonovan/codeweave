## 1. Scope and implementation
- [x] 1.1 Preserve graph IDs, literal selectors, namespace and compiler-authority gates.
- [x] 1.2 Verify candidate for direct, qualified, vendor-specific and fallback includes and reject invalid alternatives.

## 2. Verification
- [x] 2.1 Run the 19 unchanged original integration bodies in both lanes; retain all raw mismatches.
- [x] 2.2 Verify real MyBatis 3.5.19 builder selections with and without databaseId, source-only CLI outputs and transactional warm/fresh/no-op.
- [x] 2.3 Retain regression and selected mutation results and independent read-only review.

## Acceptance evidence
- Source: `ca8325f`; joint product: `908999e`. Independent read-only review covered vendor selection, namespace aliases, nested and compiler-owned candidates. `cargo test -p cg-indexer --test java_wiring`: 15/15.
- `verification/mybatis_variants/raw-908999e.json`: all 19 unchanged original bodies passed in the reference; 13/19 passed in both native epochs. The six remaining disagreements are reported without exceptions. The historical Spring gate is unchanged.
- `verification/mybatis_variants/compiler.json`: 15/15 observations from the pinned MyBatis 3.5.19 library, including default, MySQL and PostgreSQL selectors. No database or query execution.
- `verification/mybatis_variants/public-908999e.json`: the previous CLI emitted an impossible cross-vendor reference. Same-source upgrade republished all three files and matched a fresh index; the next sync reused three, extracted zero and did not publish. All 12 targeted transitions matched fresh results, including compiler-covered competitors, removal and restoration.
- `verification/mybatis_variants/mutations.json`: two deliberately selected, compiling guard mutations were caught. No overall parity or coverage claim.
