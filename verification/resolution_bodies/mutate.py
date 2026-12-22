#!/usr/bin/env python3
"""Replay selected source guards against private copies; a build error is not a kill."""
import sys
from pathlib import Path
sys.path.insert(0,str(Path(__file__).resolve().parents[1]/'sidekiq_nix'))
from mutate import main
mode=sys.argv.pop(1)
if mode=='go':
 faults=[
  ('accept-illegal-pointer-method','factories','if *pointer && !group.pointer_results.contains(factory)','if false && *pointer && !group.pointer_results.contains(factory)'),
  ('ignore-visible-package-write','factories','|| group.mutated.contains(factory)','|| false && group.mutated.contains(factory)'),
  ('ignore-actual-factory-arity','factories','inner.kind() != "call_expression" || !empty_field(inner, "arguments")','inner.kind() != "call_expression" || false && !empty_field(inner, "arguments")'),
  ('allow-scip-owned-function-target','resolution','|n| !covered.contains(n.file_path.as_str())','|n| true || !covered.contains(n.file_path.as_str())'),
  ('ignore-duplicate-result-type','factories','group.types.get(owner) != Some(&1) || !seen.insert(owner)','!group.types.contains_key(owner) || !seen.insert(owner)'),
 ]
 main(faults,'factories','cg-indexer-go-value-mutations','Five selected Go factory identity, arity, write and SCIP guards.')
elif mode=='nix':
 faults=[
  ('cross-with-scope','nix_lexical','|| n.kind() == "with_expression"','|| false && n.kind() == "with_expression"'),
  ('ignore-lambda-binder','nix_lexical','|v| v.contains(r.reference_name.as_str())','|v| false && v.contains(r.reference_name.as_str())'),
  ('treat-unproven-inherit-as-source','nix_lexical','(k.kind() == "inherit_from")','(k.kind() == "inherit" || k.kind() == "inherit_from")')
 ]
 main(faults,'nix_lexical','cg-indexer-nix-value-mutations','Three selected scope and declaration-source guards.')
else: raise SystemExit('expected go or nix')
