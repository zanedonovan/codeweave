#!/usr/bin/env python3
"""Compile local Java sources without running them and compare the actual invokevirtual target to the published source graph."""
import argparse,hashlib,json,re,sqlite3,subprocess,tempfile
from pathlib import Path
C='web/src/main/java/com/example/web/Handler.java'
S='service/src/main/java/com/example/service/converter/FooConverter.java'
D='dao/src/main/java/com/example/dao/converter/FooConverter.java'
CALL='package com.example.web;\nimport com.example.service.converter.FooConverter;\npublic class Handler {\n private FooConverter fooConverter;\n public String use(){ return fooConverter.convert("input"); }\n}\n'
SERVICE='package com.example.service.converter;\npublic class FooConverter {\n public String convert(String x) { return "svc:"+x; }\n}\n'
DAO=SERVICE.replace('service.converter','dao.converter').replace('svc:','dao:')
def digest(p):
    with open(p,'rb') as f:return hashlib.file_digest(f,'sha256').hexdigest()
def run(exe):
    javac=['java','-m','jdk.compiler/com.sun.tools.javac.Main'];javap=['java','-m','jdk.jdeps/com.sun.tools.javap.Main']
    binary=digest(exe);rows=[]
    with tempfile.TemporaryDirectory() as w:
        w=Path(w);repo=w/'repo';repo.mkdir();db=w/'index.db'
        def cmd(*a):return json.loads(subprocess.check_output([exe,'--repo','r','--db',db,'--json',*a]))
        for i,(name,source,target,expected,compiles) in enumerate([
            ('literal-uninitialized-field',CALL,SERVICE,S,True),
            ('explicitly-initialized',CALL.replace('fooConverter;','fooConverter = new FooConverter();'),SERVICE,S,True),
            ('retarget-import-to-decoy',CALL.replace('service.converter','dao.converter'),SERVICE,D,True),
            ('incompatible-public-signature',CALL,SERVICE.replace('convert(String x)','convert(int x)'),None,False),
            ('private-target',CALL,SERVICE.replace('public String convert','private String convert'),None,False),
            ('restore',CALL,SERVICE,S,True),
        ]):
            src={C:source,S:target,D:DAO}
            for p,v in src.items():
                dest=repo/p;dest.parent.mkdir(parents=True,exist_ok=True);dest.write_text(v)
            classes=w/f'classes{i}';classes.mkdir();pr=subprocess.run([*javac,'-proc:none','-d',classes,*[repo/p for p in src]],capture_output=True,text=True)
            if (pr.returncode==0)!=compiles:raise AssertionError((name,pr.stderr))
            jvm_target=None
            if compiles:
                output=subprocess.check_output([*javap,'-classpath',classes,'-c','com.example.web.Handler'],text=True)
                m=re.findall(r'invokevirtual\s+#\d+\s+// Method ((?:[\w/]+)\.convert:\(Ljava/lang/String;\)Ljava/lang/String;)',output)
                if len(m)!=1:raise AssertionError(output)
                jvm_target=m[0]
                required='com/example/'+('service' if expected==S else 'dao')+'/converter/FooConverter.convert:(Ljava/lang/String;)Ljava/lang/String;'
                if jvm_target!=required:raise AssertionError((name,jvm_target,required))
            rep=cmd('index' if not i else 'sync',repo)
            with sqlite3.connect(f'file:{db}?mode=ro',uri=True) as conn:nodes={x:(p,q) for x,p,q in conn.execute('select id,path,qname from node')}
            g=cmd('callees','use','--file',C);es=[e for e in g['edges'] if e['kind']=='calls']
            if expected:
                if len(es)!=1 or nodes[es[0]['to']['id']][0]!=expected or es[0].get('semantics')!='possible-virtual': raise AssertionError((name,g))
                e=es[0]
                for direction in ['callers','impact']:
                    back=cmd(direction,e['to']['id'],*(['--depth','1'] if direction=='impact' else []))
                    if not any(z['from']==e['from'] and z['to']==e['to'] and z.get('semantics')=='possible-virtual'for z in back['edges']):raise AssertionError((name,direction,back))
            elif es:raise AssertionError((name,es))
            rows.append({'case':name,'javac_accepted':compiles,'javap_declared_target':jvm_target,'graph_target':expected,'executed':False,'source_sha256':{k:hashlib.sha256(v.encode()).hexdigest()for k,v in src.items()},'published':rep['published']})
    if digest(exe)!=binary:raise RuntimeError('binary changed')
    return {'javac':subprocess.check_output([*javac,'-version'],text=True).strip(),'binary_sha256':binary,'runner_sha256':digest(__file__),'cases':rows}
if __name__=='__main__':
    a=argparse.ArgumentParser(description=__doc__);a.add_argument('binary',type=Path);a.add_argument('out',type=Path);o=a.parse_args();res=run(o.binary.resolve());o.out.write_text(json.dumps(res,indent=2)+'\n');print(res['javac'],len(res['cases']),'cases passed')
