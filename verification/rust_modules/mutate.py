#!/usr/bin/env python3
"""Seven selected semantic perturbations; compilation failure is not a kill."""
from pathlib import Path
import importlib.util
p=Path(__file__).resolve().parents[1]/"sidekiq_nix/mutate.py"
s=importlib.util.spec_from_file_location("mutate_common",p);m=importlib.util.module_from_spec(s);s.loader.exec_module(m)
FAULTS=[
    ("accept-shadowed-Rust-value","rust_modules/syntax","if !shadow.contains(&p[0]) {","if true {"),
    ("prefer-first-ambiguous-module-file","rust_modules","if let [target] = found.as_slice() {","if let Some(target) = found.first() {"),
    ("admit-nonmember-workspace-dependency","rust_modules/manifest",'ws.get("members").is_some_and(is_match)','true'),
    ("ignore-target-specific-dependency","rust_modules/manifest","if p.blocked_external.contains(name) {","if false {"),
    ("expose-dev-dependency-to-production","rust_modules/manifest","if dep.dev && !p.dev_roots.contains(root) {","if false {"),
    ("bypass-compiler-owned-intermediate-reexport","rust_modules","if self.covered.contains(p) {","if false {"),
    ("select-an-inactive-required-feature-target","rust_modules/manifest",'if tbl\n                            .get("required-features")','if tbl\n                            .get("nonexistent-gate")'),
]
if __name__=="__main__":
    import sys
    flag="--public-ambiguity-only"
    if flag in sys.argv:
        sys.argv.remove(flag)
        m.main([FAULTS[1]],"rust_modules","cg-indexer-rust-ambiguity-followup","Only the previously surviving module-selection mutant, rerun with a public ambiguous module and a positive deletion control.")
    else:
        m.main(FAULTS,"rust_modules","cg-indexer-rust-modules-mutation","Seven chosen assertion-level Rust/Cargo guards in real compiled copies; not exhaustive.")
