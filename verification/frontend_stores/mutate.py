#!/usr/bin/env python3
"""Source-ownership, ambiguity and declaration-order faults for frontend store bridging."""
import importlib.util,sys
from pathlib import Path
sys.dont_write_bytecode=True
src=Path(__file__).resolve().parents[1]/'sidekiq_nix/mutate.py'
spec=importlib.util.spec_from_file_location('framework_fault_runner',src)
runner=importlib.util.module_from_spec(spec);spec.loader.exec_module(runner)
R='frontend_stores/rtk';V='frontend_stores/vuex'
faults=[
 ('rtk-authentic-package',R,'if origin(m, factory, "@reduxjs/toolkit/query/react", "createApi")','if factory=="createApi"'),
 ('rtk-builder-identity',R,'field(*n, "object", src) == Some(builder)','field(*n, "object", src).is_some()'),
 ('rtk-declaration-order',R,'if *declared > destructure_at','if false && *declared > destructure_at'),
 ('rtk-ambiguous-hook',R,'let Some([(key, dst)]) = ends.get(hook).map(Vec::as_slice)','let Some((key, dst)) = ends.get(hook).and_then(|v|v.first())'),
 ('vuex-authentic-package',V,'if !origin(m, factory, "vuex", "createStore")','if factory!="createStore"'),
 ('vuex-local-dispatch-evidence',V,'op == "dispatch" && !id.is_empty()','op == "commit" && !id.is_empty()'),
 ('rtk-overridden-endpoint',R,'prop(x, src).is_none_or(|key| !keys.insert(key))','prop(x,src).is_none_or(|key|{keys.insert(key);false})'),
 ('vuex-not-a-published-module',V,'name != "default" && !m.exports_local_value(name)','false && name != "default" && !m.exports_local_value(name)'),
 ('es-default-proof','es_modules','name == "default" && direct(&path)','name == "default" && false && direct(&path)'),
]
if __name__=='__main__':
    if '--catalog-only' in sys.argv:
        sys.argv.remove('--catalog-only')
        runner.main([f for f in faults if f[0]=='vuex-not-a-published-module'],'frontend_stores','cg-indexer-frontend-store-catalog-mutation','isolate the Vuex catalog eligibility boundary on original JavaScript with/without an explicit value re-export; no fake symbols',lib_tests=True)
    else:
        runner.main(faults,'frontend_stores','cg-indexer-frontend-store-mutation','nine selected public-output frontend, ESM, receiver, action and declaration-order faults; not exhaustive')
