#!/usr/bin/env python3
"""Verify on-disk fixture bytes and the real returned MCP content, not a local JSON re-render."""
import argparse, contextlib, hashlib, json, os, re, select, subprocess, tempfile
from pathlib import Path
from original_bodies import HERE, original

def shell(cmd,env,where,input=None):
    p=subprocess.run(cmd,cwd=where,env=env,input=input,capture_output=True,timeout=140)
    if p.returncode:raise RuntimeError(f"{cmd[0]} failed: {p.stderr.decode(errors='replace')[-1000:]}")
    return p.stdout

@contextlib.contextmanager
def client(binary,db,repo,src,env,command=None):
    p=subprocess.Popen(command or [binary,'--db',db,'--repo',repo,'serve','--mcp'],cwd=src,env=env,stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=subprocess.DEVNULL,bufsize=0)
    seq=0
    def rpc(method,args,notification=False):
        nonlocal seq
        seq+=1;packet={'jsonrpc':'2.0','method':method,'params':args}
        if not notification:packet['id']=seq
        p.stdin.write(json.dumps(packet).encode()+b'\n')
        if notification:return
        while select.select([p.stdout],[],[],25)[0]:
            line=p.stdout.readline()
            if not line:raise ValueError('server closed without response')
            r=json.loads(line)
            if r.get('id')==seq:
                if 'error' in r:raise ValueError(r['error'])
                return r['result']
        raise TimeoutError(method)
    try:
        rpc('initialize',{'protocolVersion':'2025-11-25','capabilities':{},'clientInfo':{'name':'source-citations-test','version':'1'}})
        rpc('notifications/initialized',{},True)
        def call(tool,raw_text=False,**kwargs):
            result=rpc('tools/call',{'name':'spannercg_'+tool,'arguments':kwargs})
            if result.get('isError'):raise ValueError(result)
            [content]=result['content'];assert content['type']=='text';text=content['text'];val=text if raw_text else json.loads(text)
            return val,len(text.encode())
        yield call
    finally:
        p.stdin.close()
        try:p.wait(timeout=4)
        except subprocess.TimeoutExpired:p.terminate();p.wait(timeout=4)

def main():
    parser=argparse.ArgumentParser(description=__doc__);parser.add_argument('upstream',type=Path);parser.add_argument('binary',type=Path);parser.add_argument('output',type=Path);a=parser.parse_args()
    up=a.upstream.resolve();binary=a.binary.resolve(); pinned=original.pinned_tests(up,original.PIN,('explore-output-budget',))['explore-output-budget'].decode()
    # Execute the pinned fixture writer, not a handwritten approximation. The original
    # Vitest assertions and fixture setup remain byte-identical in the separate lane.
    begin="    const srcDir = path.join(testDir, 'src');";end="    cg = CodeGraph.initSync(testDir,"
    assert pinned.count(begin)==pinned.count(end)==1;generator=pinned[pinned.index(begin):pinned.index(end)]
    gate={}
    with tempfile.TemporaryDirectory() as w:
        tmp=Path(w);src=tmp/'corpus';src.mkdir();home=tmp/'home';home.mkdir()
        env=dict(os.environ, HOME=str(home),XDG_CONFIG_HOME=str(home),SPANNERCG_NO_DAEMON='1',SPANNERCG_NO_WATCH='1',SPANNERCG_MCP_TOOLS='explore,search')
        code="import fs from 'node:fs'; import path from 'node:path'; const testDir=process.argv[2];"+generator
        transpile="const ts=require(process.argv[1]),fs=require('fs');process.stdout.write(ts.transpileModule(fs.readFileSync(0,'utf8'),{compilerOptions:{module:ts.ModuleKind.ES2022,target:ts.ScriptTarget.ES2022}}).outputText);"
        fixture=tmp/'fixture.mjs';fixture.write_bytes(shell(['node','-e',transpile,up/'node_modules/typescript/lib/typescript.js'],env,tmp,code.encode()))
        shell(['node',fixture,src],env,tmp)
        files={str(p.relative_to(src)):p for p in (src/'src').iterdir()}
        assert len(files)==6
        # Independently execute the actual original MCP renderer against the same source
        # bytes. Node's initial index lives beside the reference corpus, not the native DB.
        import shutil
        ref=tmp/'original';shutil.copytree(src,ref)
        original_cli=['node',up/'dist/bin/codegraph.js']
        shell([*original_cli,'index',ref,'--quiet','--store-source'],env,ref)
        observations=[]
        for toggle in ('1','0'):
            ref_env={**env,'SPANNERCG_KERNEL':'0','SPANNERCG_WORKERS':'1','SPANNERCG_EXPLORE_LINENUMS':toggle}
            with client(None,None,None,ref,ref_env,[*original_cli,'serve','--mcp','--no-watch','--path',ref]) as call:
                text,size=call('explore',True,query='Session method helper')
                blocks=re.findall(r'^`{3}[^\n]*\n(.*?)^`{3}',text,re.M|re.S)
                assert blocks
                numbered=any(re.search(r'^\d+\t',b,re.M) for b in blocks)
                body=any(re.search(r'return this\.helper\d+\(arg\)',b) for b in blocks)
                assert numbered == (toggle=='1') and body
                assert not any(x in text for x in ('### Additional relevant files','Complete source code is included above','Explore budget:','// ... (gap)','// ... trimmed'))
                observations.append({'line_numbers_setting':toggle,'utf8_content_bytes':size,'utf16_content_units':len(text.encode('utf-16-le'))//2,'fenced_sections':len(blocks),'numbered_source_observed':numbered,'method_return_observed':body,'relationship_heading_observed':'**Relationships' in text})
        gate['original_six_file_mcp']=observations
        db=tmp/'graph.db'
        def index(source,retained=True):
            cmd=[binary,'--db',db,'--repo','r','index',source]
            shell(cmd+(['--store-source'] if retained else []),env,src)
        index(src)
        with client(binary,db,'r',src,env) as call:
            graph,wire=call('explore',query='Session method helper');nodes=graph['nodes']
            assert 0<wire<=graph['outputByteBudget']==19500
            assert graph['sourceBytes']==sum(len(n['code'].get('text','').encode())for n in nodes)
            assert graph['truncated'] is True
            assert set(graph['revisions'])=={'r'} and graph['revisions']['r']==graph['revision']
            keys={(n['repo'],n['id']) for n in nodes};edges=graph['edges']
            assert edges and all((e[side]['repo'],e[side]['id']) in keys for e in edges for side in ['from','to'])
            sources={};method_lines=[];partial=0
            for n in nodes:
                c=n['code']
                if not c['available']:assert c.get('reason')=='context byte budget';continue
                path=n['filePath']; lines=files[path].read_text().splitlines(); pairs=c['text'].splitlines()
                assert c['origin']=='indexedSnapshot' and pairs
                for i,row in enumerate(pairs):
                    lineno,text=row.split('\t',1);lineno=int(lineno)
                    assert lineno==c['startLine']+i and n['startLine']<=lineno<=n['endLine']
                    actual=lines[lineno-1]
                    if i==len(pairs)-1 and c['byteTruncated']:
                        assert actual.startswith(text);partial+=1
                    else:assert text==actual
                    if re.search(r'return this\.helper\d+\(arg\)',text):method_lines.append(lineno)
                assert lineno==c['endLine']; sources[path]=1+sources.get(path,0)
            assert 'src/session.ts' in sources and method_lines
            gate['six_files']={'file_sha256':{k:original.digest(v) for k,v in sorted(files.items())},'wire_content_utf8_bytes':wire,'ceiling':19500,'source_bytes':graph['sourceBytes'],'truncated':True,'nodes':len(nodes),'closed_edges':len(edges),'checked_snippets_per_file':sources,'partial_lines_checked':partial,'verified_method_body_line_numbers':sorted(set(method_lines))}
        with client(binary,db,'r',src,{**env,'SPANNERCG_EXPLORE_LINENUMS':'0'}) as call:
            toggle,_=call('explore',query='Session method helper')
            assert any(re.match(r'^\d+\t',n['code'].get('text','')) for n in toggle['nodes'])
            gate['six_files']['upstream_line_number_toggle_supported']=False
        # A second, separate corpus. Positive native syntax must beat an earlier,
        # identically named symbol in another module, on the bytes indexed by the CLI.
        other=tmp/'qualified';other.mkdir();(other/'a.erl').write_text('-module(a).\nrequest_process(X,Y,Z) -> {wrong,X,Y,Z}.\n')
        (other/'z.erl').write_text('-module(z).\nrequest_process(X,Y,Z) -> {right,X,Y,Z}.\n')
        index(other)
        with client(binary,db,'r',other,env) as call:
            g,_=call('explore',query='z:request_process/3',maxFiles=1)
            assert g['nodes'][0]['qualifiedName']=='z::request_process' and g['nodes'][0]['filePath']=='z.erl'
            assert 'right,X,Y,Z' in g['nodes'][0]['code']['text'];assert all(n['filePath']=='z.erl' for n in g['nodes'])
            blocked,_=call('search',query='request_procxss path:not_present lang:erlang');assert not blocked['nodes']
            typo,_=call('search',query='requestxprocess path:z.erl lang:erlang')
            assert any(n['qualifiedName']=='z::request_process' for n in typo['nodes']) and all(n['filePath']=='z.erl' for n in typo['nodes'])
            gate['qualified']={'top':g['nodes'][0]['qualifiedName'],'file':g['nodes'][0]['filePath'],'scoped_typo_matches':[n['qualifiedName'] for n in typo['nodes']],'absent_path_results':0}
        # Fresh store: deleting a source section on a warm DB must not be assumed.
        db=tmp/'no-source.db'; index(other,False)
        with client(binary,db,'r',other,env) as call:
            g,_=call('explore',query='z:request_process/3');assert g['nodes'] and not any(n['code']['available'] for n in g['nodes'])
            assert g['sourceBytes']==0 and 'not retained' in g['nodes'][0]['code']['reason']
            gate['not_retained']={'nodes':len(g['nodes']),'source_bytes':g['sourceBytes'],'reason':g['nodes'][0]['code']['reason']}
    result={'upstream':original.PIN,'binary_sha256':original.digest(binary),'source_sha256':original.digest(Path(__file__)),'fixture_generator_sha256':hashlib.sha256(generator.encode()).hexdigest(),'scope':'Actual local MCP text content; UTF-8 bytes exclude wire envelope. Compact JSON vs original Markdown; no token/performance claim. Original six-file synthetic fixture; Erlang qualified control is independent. Environment line-number toggle not implemented.','observed':gate}
    a.output.write_text(json.dumps(result,indent=2,ensure_ascii=False)+'\n');print(gate)
if __name__=='__main__':main()
