#!/usr/bin/env python3
"""Real published CLI snapshots and host compiler front end, never execute analyzed input."""
import argparse,hashlib,json,shutil,sqlite3,subprocess,tempfile
from pathlib import Path
H=Path(__file__).resolve().parent
def sha(data):return hashlib.sha256(data).hexdigest()
def run(cli,legacy_dot_h=False):
    rows=[json.loads(l)for p in (H.parents[1]/'crates/extract/tests/vitest-corpus').glob('*.jsonl') for l in p.read_text().splitlines()]
    metal,=filter(lambda x:x['id']=='extraction.test.ts:3088',rows)
    cuda,=filter(lambda x:x['id']=='extraction.test.ts:3449',rows)
    case={'Shaders.metal':metal['source'],'kernels/scan.cu':cuda['source'],
          'win/Cache.h':'#pragma once\nstruct Cache {};\n','other/Cache.h':'#pragma once\nstruct Cache {};\n',
          'win/use.cpp':'#include "Cache.h"\nint use(){Cache c;return 0;}\n'}
    with tempfile.TemporaryDirectory() as td:
        root=Path(td);src=root/'src';db=root/'graph.db'
        def write(p,v):
            path=src/p;path.parent.mkdir(parents=True,exist_ok=True);path.write_bytes(v.encode())
        def snapshot(verb):
            r=json.loads(subprocess.check_output([cli,'--db',db,'--repo','proof',verb,src,'--json'],timeout=60))
            with sqlite3.connect(f'file:{db}?mode=ro',uri=True)as c:
                graphs=[json.loads(x)for x, in c.execute("select data from file where repo='proof' order by path")]
                assert not c.execute('select 1 from file where source is not null').fetchone()
            return r,graphs
        for p,v in case.items():write(p,v)
        _,g=snapshot('index');_,warm=snapshot('sync');assert warm==g
        def nodes(gs):return {n['id']:n for f in gs for n in f['nodes']}
        def edges(gs):return [e for f in gs for e in f['edges']]
        def headers(gs):return [(e['source'],e['target'])for e in edges(gs) if (e.get('metadata')or{}).get('basis')=='c-family-literal-sibling-header']
        ns=nodes(g);es=edges(g);stages={n['name']:n['metadata'] for n in ns.values() if 'metalStage' in (n['metadata'] or {})}
        assert {k:(v['metalStage'],v['returnType'])for k,v in stages.items()}=={'vertexShader':('vertex','VertexOut'),'fragmentShader':('fragment','float4'),'computeBlur':('kernel','void')}
        assert any(e['kind']=='calls' and ns[e['source']]['name']=='fragmentShader' and ns[e['target']]['name']=='applyGamma' for e in es)
        assert not any(e['kind']=='extends' and ns[e['source']]['filePath']=='Shaders.metal' for e in es)
        assert headers(g)==[('file:win/use.cpp','file:win/Cache.h')]
        # Host compiler only checks quoted-header selection; never pretend to compile Metal/CUDA.
        compile=lambda path:subprocess.run(['g++','-std=c++17','-fsyntax-only',str(src/path)],capture_output=True,timeout=20).returncode
        assert compile('win/use.cpp')==0
        write('win/use.cpp','#include <Cache.h>\nint use(){return 0;}\n');_,after=snapshot('sync');assert not headers(after) and compile('win/use.cpp')!=0
        # The original free-name case's user.cc uses names without declarations.
        write('names.cc','#include <string>\nstd::string TableFileName(const std::string& p,int) {return p;}\nauto BuildName(const std::string& p)->std::string { return p; }\n')
        write('user.cc','#include <string>\nstd::string use(){return TableFileName("db",1)+BuildName("x");}\n')
        assert compile('user.cc')!=0
        write('names.h','#include <string>\nstd::string TableFileName(const std::string&,int);\nauto BuildName(const std::string&)->std::string;\n')
        write('user.cc','#include "names.h"\nstd::string use(){return TableFileName("db",1)+BuildName("x");}\n')
        assert compile('user.cc')==0
        # Phase16 rejected the valid .h. On newer binaries check the actual
        # published header; keep the explicit legacy lane available.
        refused=subprocess.run([cli,'--db',db,'--repo','proof','sync',src,'--json'],capture_output=True,timeout=60)
        if legacy_dot_h:
            assert refused.returncode!=0 and 'extract names.h' in refused.stderr.decode() and 'parse tree contains syntax errors' in refused.stderr.decode()
        else:
            assert refused.returncode==0,refused.stderr.decode()
            _,resolved=snapshot('sync');assert ('file:user.cc','file:names.h') in headers(resolved)
        (src/'names.h').rename(src/'names.hpp')
        write('user.cc',(src/'user.cc').read_text().replace('names.h','names.hpp'));assert compile('user.cc')==0
        _,fixed=snapshot('sync')
        calls_to={nodes(fixed)[e['target']]['name']for e in edges(fixed)if e['kind']=='calls' and nodes(fixed)[e['source']]['filePath']=='user.cc'}
        assert ('file:user.cc','file:names.hpp') in headers(fixed)
        return dict(cli_sha256=sha(cli.read_bytes()),harness_sha256=sha(Path(__file__).read_bytes()),literal_inputs={'metal':metal['sha256'],'cuda':cuda['sha256']},source_shapes={p:sha(v.encode())for p,v in case.items()},published_metal_stages=stages,metal_call=True,spurious_extends=False,identical_cold_warm=True,source_retained=False,sibling_include=headers(g),angle_edit_removed_local_dependency=True,cpp_compiler=subprocess.check_output(['g++','--version']).decode().splitlines()[0],compiler_rejects_undeclared_both=True,compiler_accepts_explicit_header=True,cpp_dot_h_grammar_refusal=bool(refused.returncode),same_source_dot_hpp_indexes=True,explicit_header_published=True,explicit_header_actual_published_call_targets=sorted(calls_to),gpu_sdk_runtime='not tested')
if __name__=='__main__':
    p=argparse.ArgumentParser();p.add_argument('cli',type=Path);p.add_argument('output',type=Path);p.add_argument('--legacy-dot-h',action='store_true')
    a=p.parse_args();a.output.write_text(json.dumps(run(a.cli.resolve(),a.legacy_dot_h),indent=2,ensure_ascii=False)+'\n')
