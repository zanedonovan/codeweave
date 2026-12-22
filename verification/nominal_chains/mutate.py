#!/usr/bin/env python3
"""Seven selected nominal-language faults; all are compiled and run against the same six groups."""
from pathlib import Path
import sys
sys.path.insert(0,str(Path(__file__).resolve().parents[1]/"sidekiq_nix"))
from mutate import main
base="nominal_chains"
faults=[
    ("default-private-means-accessible",base,"!sig.private || caller == owner","true || caller == owner"),
    ("ignore-local-symbol-shadow",base,"if u.shadows.contains(name) {","if false && u.shadows.contains(name) {"),
    ("ignore-factory-argument-label-and-type",base,"|| factory.sig.args != s.args",""),
    ("omit-result-superclass-traversal",base,"result = c.parent.as_deref()?;","return None;"),
    ("report-allocation-as-call",base,'(c.at, s.first.as_str(), "instantiates")','(c.at, s.first.as_str(), "calls")'),
    ("ignore-second-nominal-declaration",base,"self.count.get(n) == Some(&1)","self.count.contains_key(n)"),
    ("augment-compiler-owned-document",base,"!covered.contains(p.as_str())","true || !covered.contains(p.as_str())"),
]
if __name__=="__main__":main(faults,"nominal_chains","cg-indexer-nominal-chain-mutant","Seven single compiled faults in nominal declared target/constructor resolution; no claim about all code.")
