#!/usr/bin/env python3
"""Exercise compiling semantic guard changes; baseline must first pass."""
import sys
from pathlib import Path
sys.path.insert(0,str(Path(__file__).resolve().parents[1]/'sidekiq_nix'))
from mutate import main
faults=[
 ('go-accept-rebound-variable','go_unpack','if scope.binds.get(recv) != Some(&1)','if false && scope.binds.get(recv) != Some(&1)'),
 ('go-accept-wrong-factory-parameter','go_unpack','if b.args != t.params','if false && b.args != t.params'),
 ('go-ignore-compiler-ownership','go_unpack','if !covered.contains(p.as_str())','if true || !covered.contains(p.as_str())'),
 ('pascal-allow-strict-private','pascal_receivers','if restricted\n','if false && restricted\n'),
 ('pascal-ignore-cast-argument-type','pascal_receivers','if t != "tobject" {','if false && t != "tobject" {'),
]
main(faults,'declared_receivers','cg-indexer-declared-receivers-mutations',
     'Selected Go tuple and Pascal declared receiver semantic guard mutations.')
