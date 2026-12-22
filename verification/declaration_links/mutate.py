#!/usr/bin/env python3
"""Replay selected routing, JVM and Python-import mutations with their actual public-entry tests."""
import importlib.util
from pathlib import Path
import sys
helper=Path(__file__).resolve().parents[1]/"sidekiq_nix/mutate.py"
spec=importlib.util.spec_from_file_location("controls",helper)
controls=importlib.util.module_from_spec(spec);spec.loader.exec_module(controls)
FAULTS={
    "react_routes":[
        ("accept-lookalike-react-router-package","react_routes",'!matches!(b.module.as_str(), "react-router" | "react-router-dom")','false'),
        ("attribute-shadowed-component-to-import","react_routes","if blocked.contains(&(2 * i + 1)) {","if false {"),
    ],
    "jvm_imports":[
        ("ignore-kotlin-lexical-value-shadow","jvm_imports","if masked.contains(base) {","if false {"),
        ("import-an-instance-member-as-top-level","jvm_imports",'(Action::Import, _) if def.top_level => "imports",','(Action::Import, _) => "imports",'),
        ("treat-nonconstructible-class-as-default","jvm_imports",'(Action::Call, "class") if def.top_level && def.zero_args => "instantiates",','(Action::Call, "class") if def.top_level => "instantiates",'),
    ],
    "celery_apps":[
        ("select-first-ambiguous-provider","celery_apps","if modules.len() != 1 {","if modules.is_empty() {"),
        ("accept-repo-shadow-of-celery-distribution","celery_apps",'if executable(f, "celery").is_empty() {',"if true {"),
    ],
}
if __name__=="__main__":
    if len(sys.argv)<2 or sys.argv[1] not in FAULTS:
        raise SystemExit("usage: mutate.py {react_routes|jvm_imports|celery_apps} --root . --target target --output report.json")
    family=sys.argv.pop(1)
    controls.main(FAULTS[family],family,"cg-indexer-domain-"+family.replace("_","-"),
                  "Precisely selected behavioural faults for "+family+", not comprehensive.")
