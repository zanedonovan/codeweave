#!/usr/bin/env python3
"""Ten concrete MediatR faults observed from the actual Rust graph-indexing entry point."""
import importlib.util,sys
from pathlib import Path
sys.dont_write_bytecode=True
driver=Path(__file__).resolve().parents[1]/'sidekiq_nix/mutate.py'
spec=importlib.util.spec_from_file_location('mediatR_mutation_driver',driver)
module=importlib.util.module_from_spec(spec);spec.loader.exec_module(module)
M='mediatr'
faults=[
 ('receiver-operation',M,'if !s.op.receiver(&recv)','if false && !s.op.receiver(&recv)'),
 ('request-one-handler',M,'if s.op == Op::Send && hs.len() != 1','if false && s.op == Op::Send && hs.len() != 1'),
 ('actual-handle-response',M,'if !responses_agree(&cat, scope, b, c, ret, c)','if false && !responses_agree(&cat, scope, b, c, ret, c)'),
 ('abstract-owner',M,'if abstract_owner\n','if false && abstract_owner\n'),
 ('compiler-covered-message',M,'if covered.contains(decl.path.as_str())','if false && covered.contains(decl.path.as_str())'),
 ('shadowing-global-using',M,'self.scopes.retain(|_, s| !ambiguous.contains(s))','self.scopes.retain(|_, s| true || !ambiguous.contains(s))'),
 ('projects-must-not-collapse','mediatr/scopes','format!("project:{one}")','"project:global".to_owned()'),
 ('enclosing-namespace-shadow','mediatr/types',"p.rsplit_once('.').map(|(ns, _)| ns)","p.rsplit_once('.').and_then(|_|None::<&str>)"),
 ('reassigned-value','mediatr/sites','if banned.contains(id)','if false && banned.contains(id)'),
 ('local-type-spoof','mediatr/types','if fw(&name, v.args.len()) && self.exists(scope, &name, v.args.len())','if false && fw(&name, v.args.len()) && self.exists(scope, &name, v.args.len())')
]
if __name__=='__main__':module.main(faults,'mediatr','cg-indexer-mediatr-mutation','ten targeted public graph outcomes for MediatR; not exhaustive')
