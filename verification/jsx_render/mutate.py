#!/usr/bin/env python3
"""Inject selected, independently diagnosable faults into private copies only."""
import sys
from pathlib import Path
sys.path.insert(0,str(Path(__file__).resolve().parents[1]/'sidekiq_nix'))
from mutate import main
faults=[
    ('published-render-is-not-a-call','jsx_render','kind:"references".into(),line:Some(r.line)','kind:"calls".into(),line:Some(r.line)'),
    ('source-local-binding-shadow','jsx_render','if !veto {','if true {'),
    ('discarded-unary-not-a-possible-render','jsx_render','| "unary_expression"','| "missing_expression_type"'),
    ('discarded-nonlast-sequence','jsx_render','"sequence_expression" => kids(p).last() != Some(a),','"sequence_expression" => false,'),
    ('coalesce-router-owner-overlap','react_routes','if exact.contains(&(','if false && exact.contains(&('),
]
if __name__=='__main__':main(faults,'jsx_render','cg-indexer-jsx-render-mutations','Five selected JSX navigation, attribution and duplicate-site faults; not exhaustive.')
