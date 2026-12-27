# LLVM LCOV reconciliation witness

This is a compiler-only diagnostic outside the workspace coverage denominator. It has no dependencies and no network access. The three Rust files are the exact inputs used with rustc 1.100.1, matching LLVM 23.1.5-rust-1.100.1-stable. Compile and run in a disposable private directory:

```sh
root="$(pwd)/verification/quality/lcov_witness"
work="$(mktemp -d)"
RUSTC_BOOTSTRAP=1 rustc -C instrument-coverage -C link-dead-code \
  -Z coverage-options=branch -C opt-level=0 --edition=2021 "$root/crates/demo/src/main.rs" -o "$work/witness"
LLVM_PROFILE_FILE="$work/witness-%p.profraw" "$work/witness"
llvm="$(rustc --print sysroot)/lib/rustlib/$(rustc -vV | sed -n 's/^host: //p')/bin"
"$llvm/llvm-profdata" merge -sparse "$work"/witness-*.profraw -o "$work/merged.profdata"
"$llvm/llvm-cov" export --summary-only --instr-profile="$work/merged.profdata" "$work/witness" > "$work/summary.json"
"$llvm/llvm-cov" export --format=lcov --skip-functions --skip-expansions \
  --instr-profile="$work/merged.profdata" "$work/witness" > "$work/private.lcov"
```

All seven guarded witness steps completed with direct ownership (actual compiler, execution, merge, JSON/LCOV exports and tool version controls); the normalized source hashes are:

- main.rs: `030e631fe6fb2593bcc0a96ad01c64023618ceb8d62a51b448c2fa83da3bfb55`
- generic.rs: `cd4b8d048f209f6cf55c9618a1fbcde434bc04a80e2fc7b880171dfcf9aaeb85`
- macro_case.rs: `7084d37230ce71466b2a085fad3e022749d2592fcf65be6fd51693e482a9d816`

Actual matching JSON and LCOV data on these exact inputs establish a useful counterexample. The generic function is instantiated twice with different outcomes: the official summary has six lines, five hit, and two branches, one hit. LCOV lists all six DA as hit and both BRDA as hit. The diagnostic **withholds both maps for this file**, explicitly leaving one missing line and one missing branch outcome unattributed. It must not infer exact coordinates or reduce the official missing number.

The main file reconciles seven missing physical lines (9, 16, 23, 24, 25, 27, 29) and four missing branch outcomes on lines 6 (one), 15 (one), 24 (two). The macro-containing file reconciles one missing branch outcome on line 13, with all three official lines hit. LCOV emits numeric FNF/FNH despite the skip-functions flag, and '-' for never-observed branch rows; those rows provide no semantic true/false label.

The actual root witness receipt SHA-256 was `d33e21c3b9ec70787e38e3737eeae9b77ba938956f7282e1a5bde0a660dfae53`, JSON `7d9cf3fe9ec87b49b690b89372b090befff4c647976e799949b002d17c6e0dc6` and private LCOV `447a79f47a9eb719c315e638056c2a54489ed9dd6c1e468662519119ffff4120`. These witness outputs aren't project coverage or new counters; the parser tests preserve their normalized numeric evidence independently.
