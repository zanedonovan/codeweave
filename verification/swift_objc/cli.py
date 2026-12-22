#!/usr/bin/env python3
"""Authored source-only CLI/SQLite regression, NOT one of the pinned mock cases."""
import argparse,hashlib,json,sqlite3,subprocess,tempfile
from pathlib import Path
SWIFT='@objc(PublicChart) class Chart: NSObject {\n @objc(ping:) func foo(_ n: Int) {}\n @objc var title: String { "fixture" }\n}\n'
OBJC='@implementation Caller\n- (void)go:(PublicChart*)c { [c ping:1]; }\n@end\n'
def verify(exe):
 sha=lambda b:hashlib.sha256(b).hexdigest()
 with tempfile.TemporaryDirectory() as w:
    base=Path(w);src=base/'src';src.mkdir();db=base/'index.sqlite';(src/'Chart.swift').write_text(SWIFT);(src/'Caller.m').write_text(OBJC)
    args=['--db',str(db),'--repo','swift','--json']
    def cmd(*a):return json.loads(subprocess.check_output([exe,*args,*a],timeout=30))
    results=[]
    for phase in ('cold','identical','remove-attribute'):
        if phase=='remove-attribute':(src/'Chart.swift').write_text(SWIFT.replace('@objc(ping:) ',''))
        rpt=cmd('index' if phase=='cold' else 'sync',str(src));assert rpt['files']==2 and rpt['reused']=={'cold':0,'identical':2,'remove-attribute':1}[phase],rpt
        with sqlite3.connect(f'file:{db}?mode=ro',uri=True) as conn:
            def node(name):return json.loads(conn.execute("select data from node where repo='swift' and name=?",(name,)).fetchone()[0])
            foo,owner,title=node('foo'),node('Chart'),node('title');named=foo['metadata'].get('objcSelectorCandidate')
            assert owner['metadata']['explicitObjcClassName']=='PublicChart'
            assert title['metadata']['objcSelectorCandidate']['selectors']==['title']
            if phase!='remove-attribute': assert named['selectors']==['ping:'] and named['ownerId']==owner['id'] and named['classMember'] is False and named['runtimeVerified'] is False
            else: assert named is None
            assert not conn.execute('select 1 from file where source is not null').fetchone()
            for row, in conn.execute('select data from raw_cache'):assert json.loads(row).get('source') is None
            assert conn.execute("select count(*) from edge e join node a on a.id=e.src and a.repo=e.repo join node b on b.id=e.dst and b.repo=e.repo where e.repo='swift' and e.kind='calls' and a.path='Caller.m' and b.id=?",(foo['id'],)).fetchone()[0]==0
            read=cmd('node',foo['id']);assert foo['id'] in json.dumps(read)
            results.append(dict(stage=phase,revision=rpt['revision'],extracted=rpt['extracted'],reused=rpt['reused'],stored_source=False,declared_selectors=named['selectors'] if named else [],getter_only=title['metadata']['objcSelectorCandidate']['selectors'],objc_caller_edges_to_swift=0,public_node_read=True))
 return dict(level='authored local .54 CLI/SQLite source-navigation controls, not an Apple build',product='a3406688d1c3d7d7109e698c1194f6db53d044e2',integrated_sha='582ad980cd4843be9537cf13792f1102eecaa77f',cli_sha256=sha(exe.read_bytes()),runner_sha256=sha(Path(__file__).read_bytes()),fixtures={k:sha(s.encode()) for k,s in [('Chart.swift',SWIFT),('Caller.m',OBJC)]},results=results)
if __name__=='__main__':
 p=argparse.ArgumentParser(description=__doc__);p.add_argument('exe',type=Path);p.add_argument('output',type=Path);a=p.parse_args();d=verify(a.exe.resolve());a.output.write_text(json.dumps(d,indent=2)+'\n');print('3 actual publication states verified')
