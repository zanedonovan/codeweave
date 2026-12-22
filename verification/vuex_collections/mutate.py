#!/usr/bin/env python3
"""Seven selected faults in ownership, dispatch-context and compiler precedence gates."""
from pathlib import Path
import sys
sys.path.insert(0,str(Path(__file__).resolve().parents[1]/"sidekiq_nix"))
from mutate import main
V="frontend_stores/vuex"
C=V+"/collections"
faults=[
    ("escaped-collections-treated-as-single-owner",C,"def.uses == 2","def.uses >= 2"),
    ("accept-before-initialization",C,"def.object.end_byte() <= value.start_byte()","true"),
    ("allow-root-flag-in-spread",V,'if kids(args).any(|p| p.kind() == "spread_element")','if false && kids(args).any(|p| p.kind() == "spread_element")'),
    ("ignore-action-context-capture",V,"if unsafe_context_use(n, src, receiver.is_some())","if false && unsafe_context_use(n, src, receiver.is_some())"),
    ("allow-accessor-as-mutation",V,"!is_accessor && counts.get(name) == Some(&1)","counts.get(name) == Some(&1)"),
    ("superseded-action-can-dispatch",V,"!is_accessor && counts.get(name) == Some(&1)","!is_accessor"),
    ("namespace-evidence-not-required",V,"if h.namespaced && !h.actions.is_empty()", "if !h.actions.is_empty()"),
]
if __name__=="__main__":
    main(faults,"vuex_collections","cg-indexer-vuex-collection-mutant","Seven selected Vuex-local faults; not exhaustive.")
