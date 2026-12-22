#!/usr/bin/env python3
"""Actual published static edges, stable warm reads and independent compiler/search-path controls.
All source is synthetic or literal from the pinned test suite. No analyzed program executes.
"""
import argparse, hashlib, importlib.machinery, json, sqlite3, subprocess, tempfile
from pathlib import Path
H=Path(__file__).resolve().parent
PIN='0be8aa41994daa80a3f2262bed4c6ff12dc4494b'
def sha(b):return hashlib.sha256(b).hexdigest()
def put(base,files):
    for name,value in files.items():
        path=base/name;path.parent.mkdir(parents=True,exist_ok=True);path.write_text(value)
def compile_go(root,files):
    return subprocess.run(['go','tool','compile','-o',root/'package.o',*[root/k for k in files if k.endswith('.go')]],capture_output=True,timeout=20).returncode==0
def run(up,cli):
    suite=subprocess.check_output(['git','-C',up,'show',PIN+':__tests__/extraction.test.ts'])
    original=json.loads(subprocess.check_output(['node',H/'fixtures.cjs',up],input=suite))
    proof={};sources={}
    def snapshot(root,data,phase):
        tree=root/'src';db=root/'graph.db';put(tree,data)
        report=json.loads(subprocess.check_output([cli,'--db',db,'--repo','proof','--json','index' if phase=='cold' else 'sync',tree],timeout=45))
        with sqlite3.connect(f'file:{db}?mode=ro',uri=True)as con:
            nodes={k:(path,name,kind)for k,path,name,kind in con.execute('select id,path,name,kind from node where repo=?',('proof',))}
            edges=[]
            for (blob,) in con.execute('select data from file where repo=?',('proof',)):
                for e in json.loads(blob)['edges']:
                    md=e.get('metadata') or {}
                    edges.append((nodes[e['source']],nodes[e['target']],e['kind'],md.get('basis'),md.get('runtimeVerified'),e['line'],e['column']))
            assert not con.execute('select 1 from file where source is not null').fetchone()
        return report,edges
    def provenance(edges,kind):return [e for e in edges if e[3]==kind]
    def simple(paths):return {p:sha(s.encode())for p,s in paths.items()}
    for line,files in original.items():
        with tempfile.TemporaryDirectory() as w:
            root=Path(w);raw=root/'raw';raw.mkdir();put(raw,files);sources[line]=simple(files)
            cold,edges=snapshot(root,files,'cold');warm,again=snapshot(root,{},'sync')
            assert sorted(map(str,edges))==sorted(map(str,again)) and cold['revision']==warm['revision'] and warm['extracted']==0
            notes={'cold_revision':cold['revision'],'warm_reused':warm['reused']}
            if line=='8764':
                paths=importlib.machinery.PathFinder
                assert paths.find_spec('foo',[str(raw)]) is None
                assert Path(paths.find_spec('foo',[str(raw/'pkg')]).origin)==raw/'pkg/foo.py'
                assert not any(e[0][0]=='pkg/bar.py' and e[1][0]=='pkg/foo.py' for e in edges)
                fixes={'pkg/__init__.py':'', 'pkg/bar.py':files['pkg/bar.py'].replace('from foo import','from .foo import')}
                _,after=snapshot(root,fixes,'sync')
                assert any(e[0][0]=='pkg/bar.py' and e[1][0]=='pkg/foo.py' and e[2]=='imports' for e in after)
                notes.update(repo_root_finds_foo=False,pkg_on_import_path_finds_foo=True,explicit_relative_repair_links=True)
            elif line=='8802':
                basis='python-explicit-sibling-module';active=provenance(edges,basis);assert len(active)==1 and active[0][0][0]=='pkg/utils.py' and active[0][1][0]=='pkg/certs.py' and active[0][2]=='imports' and active[0][4] is False
                _,after=snapshot(root,{'pkg/__init__.py':'certs = 0\n'},'sync');assert not provenance(after,basis)
                notes.update(real_import=active,initializer_shadow_removes_edge=True)
            elif line=='8893':
                assert not compile_go(raw,files);active=provenance(edges,'go-parenthesized-pointer-type')
                assert len(active)==1 and active[0][1][1]=='Wrapped' and active[0][2]=='references' and active[0][4] is False
                fixed={**files,'use.go':files['use.go'].replace('x *int','x *struct{ N int }')};put(raw,fixed);assert compile_go(raw,fixed)
                _,after=snapshot(root,{'use.go':fixed['use.go']},'sync');assert len(provenance(after,'go-parenthesized-pointer-type'))==1
                _,after=snapshot(root,{'use.go':'package main\nfunc run(Wrapped *func(int), x int){(*Wrapped)(x)}\n'},'sync');assert not provenance(after,'go-parenthesized-pointer-type')
                notes.update(literal_compiles=False,same_underlying_type_compiles=True,source_type_reference=active,rebound_function_value_has_no_type_edge=True)
            elif line=='8911':
                assert compile_go(raw,files)
                reverse=[e for e in edges if e[0][0]=='codec/api.go' and e[1][0]=='codec/json.go']
                assert not reverse
                real={'codec/consumer.go':'package codec\nfunc send(v any) ([]byte,error) { return API.Marshal(v) }\n'}
                put(raw,real);assert compile_go(raw,{**files,**real})
                # Direct concrete invocation is a different program and not
                # evidence that original api.go called a method.
                wrong={**files,'codec/json.go':files['codec/json.go'].replace('Marshal(v any)','Marshal(v int)')};put(raw,wrong);assert not compile_go(raw,wrong)
                notes.update(literal_compatible_registration_compiles=True,raw_reverse_dependencies=0,explicit_interface_use_compiles=True,wrong_method_parameter_compiles=False,dispatch_verified=False)
            else:
                assert line=='9046'
                subprocess.run(['javac','-proc:none','-d',str(root/'classes'),*[str(raw/p)for p in files]],check=True,capture_output=True,timeout=30)
                active=provenance(edges,'java-same-package-annotation');assert len(active)==3 and {e[0][2]for e in active}=={'class','field','method'} and all(e[1][1]=='MyAnno' and e[2]=='decorates' for e in active)
                # Same spelling and same package in multiple roots no longer
                # names a unique declaration, including after a warm publish.
                _,after=snapshot(root,{'other/Decoy.java':'package p; @interface MyAnno {}\n'},'sync');assert not provenance(after,'java-same-package-annotation')
                notes.update(java_source_compiles=True,actual_annotated_owners=active,duplicate_package_name_removes_all=True)
            proof[line]=notes
    return dict(scope='Literal original vs separately edited/compilable controls, real CLI cold, warm and edit. Compiler results show validity for the named package only; no fixture application executes. No proof of runtime calls.',pin=PIN,suite_sha256=sha(suite),cli_sha256=sha(cli.read_bytes()),runner_sha256=sha(Path(__file__).read_bytes()),literal_reader_sha256=sha((H/'fixtures.cjs').read_bytes()),fixture_sha256=sources,go=subprocess.check_output(['go','version']).decode().strip(),javac=subprocess.check_output(['javac','-version']).decode().strip(),results=proof)
if __name__=='__main__':
    a=argparse.ArgumentParser(description=__doc__)
    for n in ('upstream','cli','output'):a.add_argument(n,type=Path)
    p=a.parse_args();d=run(p.upstream.resolve(),p.cli.resolve());p.output.write_text(json.dumps(d,ensure_ascii=False,indent=2)+'\n');print('five original projects checked with CLI and distinct search/compiler controls')
