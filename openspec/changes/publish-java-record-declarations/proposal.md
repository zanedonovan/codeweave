## Why

Java records are ordinary named source types used for DTOs, immutable data and event payloads. Both the pinned upstream Java extractor and current local published graph omit record declaration scopes, misclassify explicit member functions and omit compact constructors. Compiler-valid Java 21 sources demonstrate the gap.

## What Changes

- Publish grammar-proven record declarations using existing Java class containment, including nested and local records.
- Traverse explicit member bodies under that owner; bind explicitly spelled compact constructors to their source declaration, without fabricating a signature or implicit members.
- Preserve the pinned raw compatibility oracle, ordinary classes, source coordinates, existing error boundaries and independent provider/SCIP authority.

## Impact

Source graph declaration coverage and derivation version only. No generated record members, runtime semantics, Spring integration, compiler-exact inference or unchanged-original parity claim. Record declarations remain visible while the existing explicit record-event refusal is preserved until separate qualified Spring record support.

## Actual acceptance

The current .108 old graph reproduced the original missing records. The .109 candidate publishes explicit top-level, nested, local and anonymous-method-body record owners, same-line distinct identities, actual methods and compact/canonical constructors without implicit members. Existing compatibility and ordinary class graph evidence is unchanged. Actual 16 extraction tests, corrected complete Spring 8/8, 53 exact compiler-only/CLI operations with migration, retraction, fresh/restoration and no-op, plus 14 independent actual Spring CLI controls pass. The initial Spring regression is retained: newly published record declarations must not activate unqualified record-event links; all previous raw ten and existing typed/inline twelve event edges remain identical while the record declaration is visible. Two selected compiled mutations fail as intended and restore pristine source. Independent read-only review passed. No runtime, generated members or raw-original parity credit.
