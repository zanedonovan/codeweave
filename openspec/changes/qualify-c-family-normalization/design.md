## Context
At 1703654, 33 of these 46 pinned body identities had no evidence and 13 had tuple-only evidence. No prior full-body results for them. The 6 previously tested macro-prefix bodies and 38 preceding C++/Kotlin suite bodies remain distinct.
## Decisions
1. Keep each single-rule API distinct from the full indexing pipeline. A rule must not enable an unrelated rewrite. Preserve source byte layout, newline positions and protected literal/comment regions. Ineligible source stays unchanged; unsupported source stays visibly refused.
2. Keep unconfirmed platform macros/ambiguous scopes out of automatic links; evidence-backed fixes must pass counterexamples as well as positive compile checks. Compiler fixtures use locally defined macros and types and never execute source. Source truth and raw original assertions are separately reported.
3. Run all 46 original whole test bodies without rewriting expectations. Report rejected parser input, observed assertion mismatch and unavailable helper as different outcomes; do not score inability to run as a passing case. Use CFG/compiler controls for clarifying cases, not to relabel an unmodified expected failure.
