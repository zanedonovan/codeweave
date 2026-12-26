## Design

The existing oracle and simple 0/1/39/40/41-line probes remain. Add mixed physical lines with a multiline comment containing a fake close, blank lines, Unicode and overlapping annotation masks at 39/40/41 bodies; compare the exact prepared layout, isolated SDK byte-preservation contract and aggregate UTF-16 mask, idempotence and actual raw visitor source positions. Exercise ineligible outer branches, supported inner exact guard, continued compound opening and incomplete guard without evaluating defines.

The direct raw-literal helper controls all five prefixes, empty/ordinary/16-character delimiters, a premature lookalike close and recognized unterminated EOF; invalid prefix, quote, 17-character/space/backslash/paren/non-ASCII/tab/missing-open delimiters remain invalid. Separate exact normalizer and token tests combine a spliced ordinary literal, continued preprocessor body, block/raw literal decoys and a real following class annotation. Extract raw graph only for supported ordinary raw-string/comment/class source and verify the actual class/member/call coordinates, not arbitrary malformed syntax.

Selected compiled mutation: change only `length == 16` to `length == 17` in `cpp_raw_literal::end`; the new invalid overlong-delimiter control must fail. Restore exact production bytes before accepting tests or measured coverage. Preserve real coverage denominators and separate verification-only evidence.

Known source-derived limitation, not asserted as supported: the current C guard collector recognizes a first `#` on a continued macro replacement line as directive-looking; a literal `#ifdef __cplusplus` in an object-like macro replacement can begin an unintended guard mask against a later real outer `#endif`. This needs separate production review of directive-start versus continuation state; this QA slice neither changes that behavior nor claims it passes.

Actual hosted comparison P143→P144, identical production, adds 2/93927 lines and 3/33440 branches; cpp_raw_literal.rs 23/25→25/25 and 7/10→10/10. 100% workspace gate remains unmet; no parity or release credit.
