## 1. Implementation and verification
- [x] Review exact hosted run 51768010481, macOS ARM job 160038453258 and classify all eleven CLI library failures; keep previous failing evidence.
- [x] Independently review runtime ownership design and portable fixture patch before integrating either, then validate OpenSpec strictly.
- [x] Run focused native Linux tests: exact exited/unreaped leader, normal TERM/deadline, ignored TERM/KILL, lost wait ownership, saturated/silent/partial/EOF pipes and sequential shared deadlines; preserve fail-closed controls.
- [x] Run portable watch descriptor and publication, worktree backlink and Unix socket tests on Linux; retain negative controls and real EOF read.
- [ ] Repeat these controls on hosted macOS.
- [ ] Run full hosted macOS ARM native workspace on exact candidate; every previously failed test must pass and no other regressions, without skips or softened product guards.
- [ ] Run existing Linux native workspace on exact candidate.
- [x] Compile a safe selected fault that rejects proven exited-child cleanup before sending a signal; the intended test fails and restored native Linux CLI library passes. Never mutate lost-child handling into sending guessed process signals.
- [ ] Record exact source, workflow jobs, outcomes and remaining failures. Do not mark the platform gate passed or claim production readiness without actual hosted evidence.
