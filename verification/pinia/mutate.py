#!/usr/bin/env python3
"""Targeted Pinia faults; use a different crate artifact identity from normal indexing and other mutation sets."""
import importlib.util,sys
sys.dont_write_bytecode=True
from pathlib import Path
src=Path(__file__).resolve().parents[1]/'sidekiq_nix/mutate.py'
spec=importlib.util.spec_from_file_location('framework_fault_runner',src)
runner=importlib.util.module_from_spec(spec);spec.loader.exec_module(runner)
faults=[
 ('non-pinia-lookalike','pinia','b.module == "pinia" && b.name == "defineStore"','b.name == "defineStore"'),
 ('wrong-receiver-after-assignment','pinia','if blocked.contains(&(lex, object))','if false && blocked.contains(&(lex, object))'),
 ('missing-import-shadow-veto','pinia','Some((r, true)) = calls.get','Some((r, _)) = calls.get'),
 ('accessor-is-not-callable','pinia','(!accessor).then_some(v)','Some(v)'),
 ('alias-only-as-action-name','pinia','local.get(internal)','local.get(public)'),
 ('first-enqueue-before-binding','pinia','if binding.end > at','if binding.end <= at'),
]
if __name__=='__main__':runner.main(faults,'pinia_links','cg-indexer-pinia-mutation','six selected ESM, store-ownership and accessor mutations; not exhaustive')
