#!/usr/bin/env python3
"""Compile/link inputs, never execute analyzed source. Read back the published graph cold, warm and after edits."""
import argparse,hashlib,json,re,sqlite3,subprocess,tempfile
from pathlib import Path
H=Path(__file__).resolve().parent
def sha(x):return hashlib.sha256(x).hexdigest()
def run(cli,up,jars,legacy):
    pin='0be8aa41994daa80a3f2262bed4c6ff12dc4494b'
    suite=subprocess.check_output(['git','-C',up,'show',pin+':__tests__/extraction.test.ts']).decode()
    with tempfile.TemporaryDirectory() as td:
        tmp=Path(td);src=tmp/'src';src.mkdir();db=tmp/'archive'
        def write(p,s):(src/p).write_text(s)
        def command(verb):return subprocess.run([cli,'--db',db,'--repo','proof',verb,src,'--json'],capture_output=True,timeout=60)
        def indexed(verb):
            r=command(verb);assert r.returncode==0,r.stderr.decode()
            with sqlite3.connect(f'file:{db}?mode=ro',uri=True)as c:
                assert not c.execute('SELECT 1 FROM file WHERE source IS NOT NULL').fetchone()
                fs=[json.loads(i)for i, in c.execute('SELECT data FROM file ORDER BY path')]
            ns={n['id']:(f['path'],n['name'])for f in fs for n in f['nodes']}
            return sorted((ns[e['source']],ns[e['target']],e['kind'],e.get('line'),e.get('column'))
                          for f in fs for e in f['edges']if (e.get('metadata')or{}).get('basis')in ('cpp-shared-header-free-function','scala-same-package-generic-trait'))
        original=suite.split("describe('Scala cross-file dependencies'")[1].split('describe(')[0]
        scala=dict(re.findall(r"path.join\(src, '(.*?)'\),\s*`(.*?)`",original,re.S));assert len(scala)==4
        for p,s in scala.items():write(p,s)
        cp=':'.join(str(jars/(k+'-2.13.16.jar')) for k in ('scala-compiler','scala-library','scala-reflect'))
        subprocess.run(['java','-cp',cp,'scala.tools.nsc.Main','-usejavacp','-d',str(tmp),*[src/p for p in scala]],check=True,capture_output=True,timeout=45)
        def link():
            return subprocess.run(['g++','-std=c++17','-shared','-fPIC','-Wl,--no-undefined',src/'names.cc',src/'use.cc','-o',tmp/'libproof.so'],capture_output=True,timeout=30).returncode
        defs='std::string TableFileName(const std::string& p,int) {return p;}\nauto BuildName(const std::string& p)->std::string { return p; }\n'
        use='std::string use(){/*💡*/return TableFileName("db",1)+BuildName("x");}\n'
        decl='#include <string>\nstd::string TableFileName(const std::string&,int);\nauto BuildName(const std::string&)->std::string;\n'
        write('names.cc','#include <string>\n'+defs);write('use.cc','#include <string>\n'+use)
        assert link()!=0
        before=indexed('index');assert not any(k=='calls' for _,_,k,_,_ in before)
        stages={}
        # Physical directory is only a selection bound: a duplicate FQN
        # elsewhere in the checkout (even another source root) must veto it.
        (src/'other').mkdir()
        write('other/Semigroup.scala',scala['Semigroup.scala'])
        dup=indexed('sync')
        assert not any(e[0][1]=='Monoid' and e[1][1]=='Semigroup' for e in dup)
        (src/'other/Semigroup.scala').unlink()
        restored=indexed('sync')
        assert any(e[0][1]=='Monoid' and e[1][1]=='Semigroup' for e in restored)==(not legacy)
        for ext in ('h','hpp'):
            head='names.'+ext;inc='#include "'+head+'"\n'
            write(head,decl);write('use.cc',inc+use);write('names.cc',inc+defs);assert link()==0
            if legacy and ext=='h':
                r=command('sync');assert r.returncode and b'extract names.h' in r.stderr;stages[ext]='parse refused'
            else:
                found=indexed('sync');assert indexed('sync')==found
                calls=[i for i in found if i[2]=='calls'];assert {x[1] for x in calls}==(set() if legacy else {('names.cc','BuildName'),('names.cc','TableFileName')})
                scala_edges=[i for i in found if i[2]!='calls'];assert {x[0][1] for x in scala_edges}==(set() if legacy else {'Monoid','fold','intMonoid'})
                if not legacy:assert all(x[0]==('use.cc','use') and x[3]==2 and x[4]==len(use[:use.index(x[1][1])].encode('utf-16-le'))//2 for x in calls)
                stages[ext]=found
                write('names.cc','#include <string>\n'+defs);assert link()==0;assert not any(k=='calls' for _,_,k,_,_ in indexed('sync'))
            (src/head).unlink()
        return dict(upstream=pin,cli_sha256=sha(cli.read_bytes()),script_sha256=sha(Path(__file__).read_bytes()),scala_source_sha256={k:sha(v.encode()) for k,v in scala.items()},
             cpp_source_sha256={k:sha(v.encode())for k,v in [('decl',decl),('defs',defs),('use',use)]},scalac='2.13.16',gpp=subprocess.check_output(['g++','--version']).decode().splitlines()[0],
             duplicate_fqn_veto=True,original_unbound_rejected=True,corrected_linked=True,results=stages,never_executed_inputs=True)
if __name__=='__main__':
    a=argparse.ArgumentParser()
    for k in ('cli','upstream','scala_jars','output'):a.add_argument(k,type=Path)
    a.add_argument('--legacy',action='store_true');p=a.parse_args();p.output.write_text(json.dumps(run(p.cli.resolve(),p.upstream.resolve(),p.scala_jars.resolve(),p.legacy),indent=2,ensure_ascii=False)+'\n')
