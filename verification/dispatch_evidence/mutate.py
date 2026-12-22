#!/usr/bin/env python3
"""Seven selected semantic faults, compiled and executed one at a time."""
from pathlib import Path
import sys
sys.path.insert(0,str(Path(__file__).resolve().parents[1]/"sidekiq_nix"))
from mutate import main
faults=[
    ("accept-imitation-sdk","dispatch_evidence/dart","if !i.flutter {","if false && !i.flutter {"),
    ("accept-wrong-state-receiver","dispatch_evidence/dart",'this.kind() == "this" && member.kind()', 'matches!(this.kind(),"this"|"identifier") && member.kind()'),
    ("ignore-local-call-shadow","dispatch_evidence/dart","let bare = !shadow(method, s) && !shadow(b, s);","let bare = true;"),
    ("same-method-spelling-not-signature","dispatch_evidence/java","                    && signature(*m, s).as_ref() == Some(&sig)",'                    && decl_name(*m,s)==Some(sig.name)'),
    ("weaker-access-is-an-override","dispatch_evidence/java","&& access(target) >= if interface { 3 } else { access(*m) }", "&& true"),
    ("fake-override-annotation","dispatch_evidence/java",'"Override" => plain_allowed,','"Override" => true,'),
    ("compiler-coverage-ignored","dispatch_evidence","!covered.contains(p.as_str())","true || !covered.contains(p.as_str())"),
]
if __name__=="__main__":
    main(faults,"dispatch_evidence","cg-indexer-dispatch-evidence-mutant","Seven selected tests of semantic dispatch boundaries; not exhaustive.")
