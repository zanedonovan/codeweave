#!/usr/bin/env python3
"""Exercise actual CLI and rmcp output modes; no output rewriting or live source reads."""
import argparse
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import re
import secrets
import signal
import subprocess
import tempfile
import sys
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
SUPPORT = HERE.parent / 'worktree_bodies/controls.py'
spec = importlib.util.spec_from_file_location('worktree_controls', SUPPORT)
wt = importlib.util.module_from_spec(spec)
spec.loader.exec_module(wt)
sys.path.insert(0,str(HERE.parent/'mcp_scope'))
from ordered import exchange


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def result(reply):
    assert reply['isError'] is False, reply
    [content] = reply['content']
    assert content['type'] == 'text'
    return content['text']


def run(binary):
    def run_cmd(*args):
        return subprocess.run([str(x) for x in args], capture_output=True, timeout=60)

    def checked(*args):
        p = run_cmd(*args)
        assert p.returncode == 0, (p.returncode, p.stderr.decode(errors='replace')[-1000:])
        return p.stdout.decode()

    observed = {}
    with tempfile.TemporaryDirectory() as name:
        t = Path(name).resolve(); src = t / 'main'; src.mkdir()
        db = t / 'graph.sqlite'; no_source = t / 'metadata.sqlite'
        (src / 'a.ts').write_text('export function request(){return "OLD_INDEXED_MARKER"}\n')
        (src / 'b.ts').write_text('export function request(){return "OTHER_INDEXED_MARKER"}\n')
        (src / 'sample.properties').write_text('password=NEVER_SHOW_SECRET_VALUE\n')
        git = lambda *a: checked('git','-c','commit.gpgsign=false','-c','core.hooksPath=/dev/null','-c','user.name=fixture','-c','user.email=test@localhost','-C',src,*a)
        git('init','-q','--template='); git('add','.'); git('commit','-qm','initial')
        pre = [binary,'--db',db,'--repo','r']
        checked(*pre,'index',src,'--store-source')
        checked(binary,'--db',no_source,'--repo','r','index',src)
        # Unpublished live edit and alternative linked worktree must never change held source.
        (src / 'a.ts').write_text('export function request(){return "LIVE_NOT_INDEXED"}\n')
        other = src / 'wt-private'; git('worktree','add','-qb','feature',other)
        (other / 'a.ts').write_text('export function wrongBranch(){return "OTHER_WORKTREE"}\n')
        native = json.loads(checked(*pre,'node','--file','a.ts'))
        assert 'OLD_INDEXED_MARKER' in native['code']['text'] and 'LIVE_NOT_INDEXED' not in native['code']['text']
        md = checked(*pre,'node','--file','a.ts','--markdown')
        assert '1\texport function request' in md and 'OLD_INDEXED_MARKER' in md and 'LIVE_NOT_INDEXED' not in md
        assert 'past the end' in checked(*pre,'node','--file','a.ts','--offset','999','--markdown')
        assert run_cmd(*pre,'node','--file','a.ts','--json','--markdown').returncode != 0
        assert run_cmd(*pre,'node','--file','a.ts','--path',src,'--markdown').returncode != 0
        assert run_cmd(*pre,'explore','request','--json','--markdown').returncode != 0
        ambiguous = checked(*pre,'node','request','--include-code','--markdown')
        assert ambiguous.count('**Location:**')==2 and 'OLD_INDEXED_MARKER' in ambiguous and 'OTHER_INDEXED_MARKER' in ambiguous
        withheld = checked(*pre,'node','--file','sample.properties','--markdown')
        assert 'withheld' in withheld and 'NEVER_SHOW_SECRET_VALUE' not in withheld
        meta = checked(binary,'--db',no_source,'--repo','r','node','--file','a.ts','--markdown')
        assert 'not retained' in meta and 'OLD_INDEXED_MARKER' not in meta and 'LIVE_NOT_INDEXED' not in meta
        observed['actual_cli_snapshot_privacy_and_conflicts'] = True
        observed['actual_cli_ambiguous_definition_count'] = 2
        with wt.stdio(binary,db,'r',[]) as call:
            raw = json.loads(result(call('node',{'file':'a.ts'})))
            assert raw==native
            ceiling = json.loads(result(call('explore',{'query':'request'})))['outputByteBudget']
        with wt.stdio(binary,db,'r',['--response-format','markdown']) as call:
            assert result(call('node',{'file':'a.ts'}))==md
            own = result(call('explore',{'query':'request'}))
            assert 'Found ' in own and 'OLD_INDEXED_MARKER' in own and 'LIVE_NOT_INDEXED' not in own
            assert re.search(r'^\d+\t', own, re.M)
            assert json.loads(result(call('search',{'query':'request'})))['repo']=='r'
            assert len(own.encode()) <= ceiling
        with patch.dict(os.environ, {'SPANNERCG_EXPLORE_LINENUMS':'0'}):
            with wt.stdio(binary,db,'r',['--response-format','markdown']) as call:
                plain = result(call('explore',{'query':'request'}))
                assert 'OLD_INDEXED_MARKER' in plain and not re.search(r'^\d+\t',plain,re.M)
                assert result(call('node',{'file':'a.ts'}))==md
        with wt.stdio(binary,db,'r',['--response-format','markdown','--project-root',src,'--worktree-start',other]) as call:
            text = result(call('node',{'file':'a.ts'}))
            assert 'different git worktree' in text and 'OLD_INDEXED_MARKER' in text and 'OTHER_WORKTREE' not in text
        frames=[{'id':1,'method':'initialize','params':{'protocolVersion':'2025-11-25','capabilities':{},'clientInfo':{'name':'indexed-markdown','version':'1'}}},
                {'method':'notifications/initialized','params':{}},
                {'id':2,'method':'tools/list','params':{}},
                {'id':3,'method':'tools/call','params':{'name':'spannercg_node','arguments':{'file':'a.ts'}}}]
        replies=exchange([*pre,'serve','--mcp','--response-format','markdown'],frames)
        assert {tool['name'] for tool in replies[1]['result']['tools']}=={'spannercg_explore'}
        assert replies[2]['error']['code']==-32602 and 'OLD_INDEXED_MARKER' not in json.dumps(replies[2])
        observed['actual_default_json_and_explicit_stdio_same_snapshot'] = True
        observed['actual_explicit_local_worktree_notice_preserved'] = True
        observed['actual_markdown_does_not_expand_default_tool_grant'] = True
        token = secrets.token_urlsafe(34); tf = t/'token'; tf.write_text(token); tf.chmod(0o600)
        with tempfile.TemporaryFile() as logs:
            server=subprocess.Popen([binary,'--db',db,'--repo','r','http','--tools','all','--response-format','markdown','--listen','127.0.0.1:0','--token-file',tf],stdout=subprocess.DEVNULL,stderr=logs)
            try:
                def endpoint():
                    logs.seek(0); m=re.search(r'(http://127\.0\.0\.1:[0-9]+)/mcp',logs.read().decode()); return m and m[1]
                url = wt.net.wait(endpoint,'explicit HTTP startup')
                query=('node',{'file':'a.ts'})
                code,body=wt.net.read_endpoint(url,'invalid',query=query)
                assert code==401 and 'OLD_INDEXED_MARKER' not in body
                code,body=wt.net.read_endpoint(url,token,query=query)
                assert code==200 and result(json.loads(body)['result'])==md
                assert str(t) not in body and token not in body
                frames=[{'id':1,'method':'initialize','params':{'protocolVersion':'2025-11-25','capabilities':{},'clientInfo':{'name':'indexed-markdown','version':'1'}}},
                        {'method':'notifications/initialized','params':{}},
                        {'id':2,'method':'tools/call','params':{'name':'spannercg_node','arguments':{'file':'a.ts'}}}]
                responses=exchange([binary,'connect','--url',url+'/mcp','--token-file',tf],frames)
                assert result(responses[1]['result'])==md
                code,body=wt.net.read_endpoint(url,token,query=('node',{'file':'a.ts','projectPath':str(other)}))
                assert 'OLD_INDEXED_MARKER' not in body and str(t) not in body and (code>=400 or '"error"' in body or '"isError":true' in body)
            finally:
                server.send_signal(signal.SIGINT)
                try: assert server.wait(5)==0
                except subprocess.TimeoutExpired:server.kill();server.wait();raise
        observed['actual_explicit_http_authorization_and_project_path_refusal'] = True
        observed['actual_rendered_explore_utf8_bytes'] = len(own.encode())
    return observed


if __name__ == '__main__':
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('binary',type=Path);p.add_argument('out',type=Path);a=p.parse_args()
    b=a.binary.resolve();before=digest(b)
    with tempfile.TemporaryDirectory() as h:
        env={k:v for k,v in os.environ.items() if not k.startswith(('SPANNERCG_','CODEWEAVE_','GOOGLE_','CLOUDSDK_','GIT_'))}
        env.update(HOME=h,XDG_CONFIG_HOME=h,XDG_CACHE_HOME=h,GIT_CONFIG_GLOBAL='/dev/null',GIT_CONFIG_NOSYSTEM='1')
        env.setdefault('LLVM_PROFILE_FILE',h+'/profile-%m-%p.profraw')
        with patch.dict(os.environ,env,clear=True):
            observed=run(b)
    assert digest(b)==before
    receipt={'binary_sha256':before,'source_sha256':digest(Path(__file__)),'worktree_helper_sha256':digest(SUPPORT),'http_helper_sha256':digest(HERE.parent/'reopen_bodies/control.py'),'bridge_helper_sha256':digest(HERE.parent/'mcp_scope/ordered.py'),'observed':observed}
    a.out.write_text(json.dumps(receipt,indent=2)+'\n');print(json.dumps(observed))
