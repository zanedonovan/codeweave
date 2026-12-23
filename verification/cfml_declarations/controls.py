#!/usr/bin/env python3
"""Exercise the actual local CLI; inspect graph storage read-only. No fixture is executed."""
from pathlib import Path
import argparse,hashlib,json,sqlite3,subprocess,tempfile
def sha(p):return hashlib.sha256(p.read_bytes()).hexdigest()
M='handlers/Main.cfc';S='svc/Service.cfc';I='types/IFace.cfc';B='handlers/Base.cfc'
def run(cli,legacy=False):
 with tempfile.TemporaryDirectory() as tmp:
    w=Path(tmp);root=w/'src';db=w/'main.db'
    def write(path,s):p=root/path;p.parent.mkdir(parents=True,exist_ok=True);p.write_text(s)
    def read(archive,cmd):
        reply=json.loads(subprocess.check_output([cli,'--db',archive,'--repo','proof',cmd,root,'--json'],timeout=45))
        with sqlite3.connect(f'file:{archive}?mode=ro',uri=True)as c:
            assert not c.execute('SELECT 1 FROM file WHERE source IS NOT NULL').fetchone()
            rows=[json.loads(s) for s, in c.execute('SELECT data FROM file ORDER BY path')]
        ns={n['id']:(f['path'],n['kind'],n['name'],n['qualifiedName'],n['startLine'],n['startColumn']) for f in rows for n in f['nodes']}
        edges=sorted((ns[e['source']],ns[e['target']],e['kind'],e.get('line'),e.get('column'),json.dumps(e.get('metadata'),sort_keys=True))for f in rows for e in f['edges'])
        return dict(nodes=sorted(ns.values()),edges=edges),reply
    def snap(cmd='sync'):
        a,r=read(db,cmd)
        fresh=w/'fresh.db'
        if fresh.exists():fresh.unlink()
        assert a==read(fresh,'index')[0]
        return a
    def faces(g):return {(a[2],b[0],b[2],k)for a,b,k,*_ in g['edges']if a[0]==M and k in ('calls','extends','implements')}
    def source(body='var x=new svc.Service(); return x.save(1);',base='./Base'):
        return 'component extends="'+base+'" implements="types.IFace" {\n function go(){ '+body+' }\n function unknown() { return variables.missing.save(2); }\n}\n'
    def method(access='public'):return '<cfcomponent><cffunction name="save" access="'+access+'"><cfreturn 1></cffunction></cfcomponent>'
    call=('go',S,'save','calls'); extends=('Main',B,'Base','extends'); impl=('Main',I,'IFace','implements')
    write('Mixed.cfc','component {function save(){return 1;} function chain(){ return x.build().save(); } }')
    write(M,source());write(B,'component {}');write(I,'interface { public function foo(); }');write(S,method());write('decoy/Service.cfc',method())
    start=snap('index');wanted=set() if legacy else {call,extends,impl};assert faces(start)==wanted,(faces(start),wanted)
    chain_false_edge=any(a[0]==b[0]=='Mixed.cfc' and (a[2],b[2],k)==('chain','save','calls') for a,b,k,*_ in start['edges'])
    assert chain_false_edge==legacy
    if not legacy:
        cod=source();line=2;col=cod.splitlines()[1].index('x.save')
        witness=[(a,b,l,c,json.loads(m))for a,b,k,l,c,m in start['edges']if a[0]==M and a[2]=='go' and k=='calls']
        assert len(witness)==1 and witness[0][2:]==(line,col,{'basis':'cfml-declared-receiver','runtimeVerified':False}),witness
    assert snap()==start
    cases={}
    def observe(label,expected):
        a=faces(snap());assert a==expected,(label,a,expected)
        cases[label]=sorted(a)
    for label,access in [('private','private'),('package','package'),('computed-access','#accessMode#')]:
        write(S,method(access));observe(label,wanted-{call})
    write(S,'<cfcomponent><cfif flag><cffunction name="save"><cfreturn 1></cffunction></cfif></cfcomponent>')
    observe('conditional-declaration',wanted-{call})
    write(S,method());write('handlers/svc/Service.cfc',method());observe('nearer-competing-root',wanted-{call})
    (root/'handlers/svc/Service.cfc').unlink()
    write('svc/service.cfc',method());observe('case-fold-collision',wanted-{call})
    (root/'svc/service.cfc').unlink()
    write(M,source('var x=new svc.Service(); x=new decoy.Service(); return x.save(1);'));observe('reassigned',wanted-{call})
    write(M,source('var x=new svc.Service(); return x.missing(1);'));observe('unknown-member',wanted-{call})
    write(M,source(base='missing.handlers.Base'));observe('unconfigured-loader-map',wanted-{extends})
    write(I,'component {}');observe('class-is-not-interface',wanted-{extends,impl})
    write(I,'interface { public function foo(); }');write(M,source());assert snap()==start
    return dict(binary=sha(cli),script=sha(Path(__file__)),cold=sorted(faces(start)),edited=cases,noop_and_restore=True,
                fresh_equal_at_every_step=True,no_source_retention=True,cfml_or_sql_executed=False,unbound_chain_mistaken_for_local=chain_false_edge)
if __name__=='__main__':
    a=argparse.ArgumentParser();a.add_argument('cli',type=Path);a.add_argument('out',type=Path);a.add_argument('--legacy',action='store_true');p=a.parse_args();p.out.write_text(json.dumps(run(p.cli.resolve(),p.legacy),indent=2)+'\n')
