#!/usr/bin/env python3
"""Measure static dispatch, scope, identity and SCIP safeguards on isolated sources."""
import sys
from pathlib import Path
sys.path.insert(0,str(Path(__file__).resolve().parents[1]/'sidekiq_nix'))
from mutate import main
FAULTS=[
    ('permit-instance-factory','java_factory','!has(*factory, "static") || !clean_method(*factory)','!clean_method(*factory)'),
    ('ignore-value-shadow','java_factory','if self.blocked.contains(name) {','if false && self.blocked.contains(name) {'),
    ('ignore-duplicate-package-type','java_factory','self.definitions.get(q) == Some(&1)','self.definitions.contains_key(q)'),
    ('allow-scip-owned-function','java_factory','!covered.contains(p.as_str())','true || !covered.contains(p.as_str())'),
]
if __name__=='__main__':main(FAULTS,'java_factory','cg-indexer-java-factory-mutation','Four chosen local Java chain proof guards, not exhaustive mutation coverage.')
