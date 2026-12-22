#!/usr/bin/env python3
"""Verify cross-repository calls using two real scip-typescript indexes (no synthetic protobuf)."""
import argparse,json,shutil,subprocess,tempfile
from pathlib import Path
p=argparse.ArgumentParser(description=__doc__)
p.add_argument('binary',type=Path);p.add_argument('emitter',type=Path)
p.add_argument('--workdir',type=Path)
a=p.parse_args();binary=a.binary.resolve();compiler=a.emitter.resolve()
def write(f,s):
    f.parent.mkdir(parents=True,exist_ok=True)
    f.write_text(s)
def run(*cmd):
    proc=subprocess.run(cmd,capture_output=True,text=True)
    if proc.returncode:
        raise RuntimeError(f'{Path(str(cmd[0])).name} {cmd[1:]} failed: {proc.stderr}')
    return proc.stdout
def q(db,repo,*args):
    return json.loads(run(binary,'--db',db,'--repo',repo,*args))
def init(d,name):
    write(d/'package.json',json.dumps({'name':name,'version':'1.2.3','types':'index.ts','main':'index.ts'}))
    write(d/'tsconfig.json',json.dumps({'compilerOptions':{'target':'es2020','module':'commonjs','strict':True},'include':['index.ts']}))
def main(w):
    lib=w/'supplier';app=w/'app';db=w/'graph.sqlite'
    init(lib,'qa-invoice');init(app,'qa-checkout')
    write(lib/'index.ts','export function settleInvoice(cents: number): number { return cents + 1; }\n')
    write(app/'index.ts',"import { settleInvoice } from 'qa-invoice';\nexport function checkout(cents: number) { return settleInvoice(cents); }\nexport function getCalculator() { return settleInvoice; }\n")
    # Emulate normal installed npm package layout. No network, shell hooks or consumer scripts.
    dep=app/'node_modules'/'qa-invoice';dep.mkdir(parents=True)
    for name in ('package.json','index.ts'):shutil.copy(lib/name,dep/name)
    results={}
    for d,repo in ((lib,'supplier'),(app,'consumer')):
        out=w/(repo+'.scip')
        run(compiler,'index','--cwd',str(d),'--output',str(out),'--no-progress-bar')
        result=q(db,repo,'index',str(d),'--scip',str(out),'--store-source')
        results[repo]=result.get('scip')
    # Remove checkouts: runtime evidence must come from the shared SQLite graph only.
    renamed=w/'archived-supplier';lib.rename(renamed)
    app.rename(w/'archived-consumer')
    calls=q(db,'consumer','callees','checkout')
    refs=q(db,'consumer','callees','getCalculator')
    incoming=q(db,'supplier','callers','settleInvoice')
    def assert_link(graph,kind,source,target,from_id=None,to_id=None):
        def match(e):
            return e.get('kind')==kind and e.get('provenance')=='scip' and e['from']['repo']==source and e['to']['repo']==target and (from_id is None or e['from']['id']==from_id) and (to_id is None or e['to']['id']==to_id)
        assert any(match(e) for e in graph['edges']), ('missing',kind,source,target,graph)
    assert_link(calls,'calls','consumer','supplier')
    assert_link(refs,'references','consumer','supplier')
    assert not any(e['kind']=='calls' and e['to']['repo']=='supplier' for e in refs['edges']),refs
    assert_link(incoming,'calls','consumer','supplier')
    assert_link(incoming,'references','consumer','supplier')
    assert set(incoming['revisions'])=={'consumer','supplier'},incoming
    source=q(db,'supplier','node','settleInvoice','--include-code')
    assert 'return cents + 1' in source['nodes'][0]['code']['text'],source
    # Second distinct repository publishes the exact same package+version and symbol.
    # Such ambiguous targets must not be joined to either supplier.
    q(db,'fork','index',str(renamed),'--scip',str(w/'supplier.scip'))
    ambiguous=q(db,'consumer','callees','checkout')
    assert not any(e['to']['repo'] in {'supplier','fork'} for e in ambiguous['edges']),ambiguous
    return {'producer':'@sourcegraph/scip-typescript@0.6.2','fixtures':'two local TypeScript packages, independent compiler-produced files',
            'documents':results,'same_named_repo_files':'both named index.ts','consumer_call_crosses_to_supplier':True,
            'bare_function_read_is_reference_not_invocation':True,'incoming_preserves_call_and_read':True,
            'query_reports_both_snapshot_revisions':True,'source_read_after_both_roots_moved':True,
            'second_definition_same_package_and_version_suppresses_ambiguous_cross_repo_link':True}
if a.workdir:
    a.workdir.mkdir(parents=True,exist_ok=False);print(json.dumps(main(a.workdir.resolve()),indent=2))
else:
    with tempfile.TemporaryDirectory() as w: print(json.dumps(main(Path(w)),indent=2))
