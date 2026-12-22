"""Unmodified source/expectations; honest exclusions of two non-portable conditions on POSIX."""
import argparse, hashlib, importlib.util, json, os, re, subprocess, tempfile
from pathlib import Path
from unittest.mock import patch
HERE=Path(__file__).resolve().parent
ss=importlib.util.spec_from_file_location('lane',HERE.parent/'portable_bodies/run.py')
lib=importlib.util.module_from_spec(ss);ss.loader.exec_module(lib)
GROUPS={'security':('MCP Input Validation',[367,373,379,384,390,396,402,428,433,438,443,448,457,469]),
        'mcp-tool-allowlist':('SPANNERCG_MCP_TOOLS allowlist',[28,37,42,47,52,57,64]),
        'mcp-tool-annotations':('(?:Read-only annotations|Live tool surface)',[52,57,65,103])}
def h(p):return hashlib.sha256(Path(p).read_bytes()).hexdigest()
def run(up,cli):
    if os.name!='posix':raise ValueError('this evidence lane is POSIX only')
    before=h(cli);sources=lib.pinned_tests(up,lib.PIN,GROUPS)
    scanner=HERE.parent/'quality/test_declarations.cjs'
    census=json.loads(subprocess.check_output(['node',scanner,up,'--all-static-titles']))
    cases=[]
    with tempfile.TemporaryDirectory() as work:
        for name,(pattern,lines) in GROUPS.items():
            f=name+'.test.ts'; known={r['line']:r for r in census['__tests__/'+f] if r['line'] in lines}
            if set(known)!=set(lines):raise ValueError('missing declaration')
            sel=lambda line:known[line]['full_title']
            cpp={name:sources[name]}
            env=({'SPANNERCG_MCP_TOOLS':'search,callers,callees,impact,node,explore'} if name=='security' else {})
            with patch.dict(os.environ,env):
                n=len(lines)-(name=='security')
                ref=lib.lane(Path(work)/name,up,cli,False,cpp,pattern=pattern,expected_count=n,require_assertions=True)
                rx=pattern if name!='security' else '^MCP Input Validation (?!should truncate oversized tool output$)'
                aliases=['../src/index','../src/mcp/tools'] if name!='mcp-tool-annotations' else ['../src/mcp/tools','../src']
                rust=lib.lane(Path(work)/name,up,cli,True,cpp,pattern=rx,expected_count=n-(name=='security'),
                              alias_names=aliases,adapter_path=HERE/'adapter.mjs',support_modules={'wire.py':HERE/'wire.py'},require_assertions=True)
            if set(ref)!={(f,sel(i)) for i in lines if not(name=='security' and i==469)}:raise ValueError('ref case selection changed')
            if set(rust)!={(f,sel(i)) for i in lines if not(name=='security' and i in {402,469})}:raise ValueError('native case selection changed')
            for i in lines:
                k=(f,sel(i)); reason='windows-only (not run)' if i==469 else 'reference injects a JS-only fake graph; separate real 3000-row probe' if i==402 else None
                cases.append(dict(file=f,line=i,platform_skipped=(name=='security' and i==469),end=known[i]['end'],title=sel(i),reference=ref.get(k),rust=rust.get(k),unpaired_reason=reason))
    if before!=h(cli) or sources!=lib.pinned_tests(up,lib.PIN,GROUPS):raise ValueError('subject changed')
    if not all(r['reference']['status']=='passed' for r in cases if r['reference']):raise ValueError('original failed')
    return dict(upstream=lib.PIN,binary_sha256=before,harness_sha256={str(p.relative_to(HERE.parent)):h(p) for p in (Path(__file__).resolve(),HERE/'wire.py',HERE/'adapter.mjs',scanner,HERE.parent/'portable_bodies/run.py')},
                suite_sha256={n:hashlib.sha256(b).hexdigest() for n,b in sources.items()},scope='Actual serialized rmcp stdio. Master/static TS surfaces observe the native catalog through tools/list; null-project has no required checkout, live list explicitly uses --upstream-surface. Security input cohort explicitly enables its tools in both subjects. A native protocol error is not converted into ToolResult.isError. Windows and injected graph not paired.',cases=cases)
if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('upstream',type=Path);p.add_argument('cli',type=Path);p.add_argument('out',type=Path);a=p.parse_args()
    d=run(a.upstream.resolve(),a.cli.resolve());a.out.write_text(json.dumps(d,indent=2)+'\n')
    print([(k,sum(bool(v[k]) and v[k]['status']=='passed' for v in d['cases']),sum(bool(v[k]) for v in d['cases'])) for k in ('reference','rust')])
