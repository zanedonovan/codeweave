#!/usr/bin/env python3
"""Check raw omissions against exact original literals, a C syntax compiler, and independently labelled colocated controls."""
import argparse,hashlib,json,os,sqlite3,subprocess,tempfile
from pathlib import Path
H=Path(__file__).resolve().parent
def run(up,exe):
    assert subprocess.check_output(['git','-C',up,'rev-parse','HEAD'],text=True).strip()=='0be8aa41994daa80a3f2262bed4c6ff12dc4494b'
    assert not subprocess.check_output(['git','-C',up,'status','--porcelain','--','__tests__/function-ref.test.ts'])
    ds=json.loads(subprocess.check_output(['node',H/'raw_boundaries.cjs',up]))
    results=[]
    def measure(case,files,expected,compiler=None):
        with tempfile.TemporaryDirectory() as w:
            p=Path(w);d=p/'source';d.mkdir()
            for k,v in files.items():(d/k).write_text(v)
            if compiler is not None:
                cc=subprocess.run(['cc','-std=c17','-pedantic-errors','-fsyntax-only','server.c'],cwd=d,text=True,capture_output=True)
                assert (cc.returncode==0)==compiler
                if not compiler: assert 'getCommand' in cc.stderr and 'undeclared' in cc.stderr
            db=p/'db.sqlite';subprocess.run([exe,'--repo','r','--db',db,'index',d],capture_output=True,check=True)
            with sqlite3.connect(db) as cx:g=[json.loads(r[0]) for r in cx.execute("select data from file where repo='r'")]
            ns={n['id']:(f['path'],n['qualifiedName']) for f in g for n in f['nodes']}
            facts=sorted((ns[e['source']][1],ns[e['target']][1]) for f in g for e in f['edges'] if e['kind']=='references' and (e.get('metadata') or {}).get('fnRef') is True)
            assert facts==sorted(expected),(case,facts,expected)
            results.append(dict(case=case,inputs={k:hashlib.sha256(v.encode()).hexdigest() for k,v in sorted(files.items())},pairs=facts,c_syntax_check=compiler))
    c=ds['c'];measure('unchanged table names unavailable C identifiers',c,[],False)
    cpub={**c,'server.c':c['t_string.c']+c['server.c']};del cpub['t_string.c']
    measure('corrected C definition visible before initializer',cpub,[('server.c','getCommand')],True)
    p=ds['php'];bound=[('Saver::wire','Saver::onSave'),('sorter','Loader::load')]
    measure('unchanged PHP: two local values grounded, external string not loaded',p,bound)
    php={'main.php':p['main.php']+'\n'+p['handlers.php'].removeprefix('<?php\n')}
    measure('corrected PHP function declaration in same compilation unit',php,[*bound,('sorter','cmp_items')])
    return dict(binary_sha256=hashlib.sha256(exe.read_bytes()).hexdigest(),compiler=subprocess.check_output(['cc','--version'],text=True).splitlines()[0],scope='C17 syntax only, no analyzed application executed. PHP assertions establish static same-file identity, not proof of any application runtime/autoload policy.',rows=results)
if __name__=='__main__':
    a=argparse.ArgumentParser(description=__doc__);a.add_argument('upstream',type=Path);a.add_argument('cli',type=Path);a.add_argument('output',type=Path);v=a.parse_args();d=run(v.upstream.resolve(),v.cli.resolve());v.output.write_text(json.dumps(d,indent=2)+'\n');print('4 source truth controls')
