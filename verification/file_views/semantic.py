#!/usr/bin/env python3
"""Check all 20 practical behaviors without rewriting the native result to upstream Markdown."""
import argparse,hashlib,importlib.util,json,os,subprocess,sys,tempfile
from pathlib import Path
HERE=Path(__file__).resolve().parent
def load(name,path):
 s=importlib.util.spec_from_file_location(name,path);m=importlib.util.module_from_spec(s);s.loader.exec_module(m);return m
original=load('file_original',HERE/'original_bodies.py')
sys.path.insert(0,str(HERE.parent/'query_explore'))
mcp=load('q_public',HERE.parent/'query_explore'/'explore_public.py')
def fixture(up,origin,start,stop,var,dst,env):
 s=origin.decode();assert s.count(start)==1
 body=s[s.index(start):];body=body[:body.index(stop)]
 # Only the unedited pinned setup statements run, in a disposable directory.
 source=f"import fs from 'node:fs'; import path from 'node:path'; const {var}=process.argv[2];\n"+body
 gen=dst.parent/(dst.name+'-writer.mjs')
 transpile="const ts=require(process.argv[1]),fs=require('fs');process.stdout.write(ts.transpileModule(fs.readFileSync(0,'utf8'),{compilerOptions:{module:ts.ModuleKind.ES2022,target:ts.ScriptTarget.ES2022}}).outputText);"
 gen.write_bytes(mcp.shell(['node','-e',transpile,up/'node_modules/typescript/lib/typescript.js'],env,dst.parent,source.encode()))
 dst.mkdir();mcp.shell(['node',gen,dst],env,dst.parent)
 return hashlib.sha256(body.encode()).hexdigest()

def main():
 p=argparse.ArgumentParser(description=__doc__);p.add_argument('upstream',type=Path);p.add_argument('binary',type=Path);p.add_argument('output',type=Path);p.add_argument('--strict',action='store_true');a=p.parse_args()
 up=a.upstream.resolve();binary=a.binary.resolve();sources=original.base.pinned_tests(up,original.base.PIN,original.FILES); raw=original.inventory(up,sources)
 sites={(r['file'],r['line']):r for r in raw.values()};cases=[];extra={}
 def note(file,line,ok,what):
  site=sites[(file+'.test.ts',line)];cases.append({**site,'evidence':what,'status':'passed' if ok else 'failed'})
 with tempfile.TemporaryDirectory() as w:
  w=Path(w);home=w/'home';home.mkdir();env=dict(os.environ,HOME=str(home),XDG_CONFIG_HOME=str(home),SPANNERCG_MCP_TOOLS='node,explore')
  view=w/'files';rust=w/'rust';ts=w/'ts'
  fixture_hash={
   'node-file-view':fixture(up,sources['node-file-view'],"    fs.mkdirSync(path.join(dir, 'src'));",'    cg = CodeGraph.initSync','dir',view,env),
   'symbol-lookup Rust':fixture(up,sources['symbol-lookup'],"  const cfgDir = path.join(root, 'src', 'configurator');",'  return root;','root',rust,env),
   'symbol-lookup TS':fixture(up,sources['symbol-lookup'],"    const src = path.join(projectRoot, 'src');","    const CodeGraph =", 'projectRoot',ts,env)}
  db=w/'combined.db'
  def cmd(repo,*args):
   return mcp.shell([binary,'--db',db,'--repo',repo,*args],env,w).decode()
  for repo,path in [('view',view),('rust',rust),('ts',ts)]:cmd(repo,'index',path,'--store-source')
  f='node-file-view'
  with mcp.client(binary,db,'view',view,env) as call:
   def file(path,**kw):return call('node',file=path,**kw)[0]
   b=file('b.ts');s=(view/'src/b.ts').read_text();exp=''.join(f'{i}\t{x}\n' for i,x in enumerate(s.split('\n'),1))
   note(f,66,b['file']=='src/b.ts' and b['code']['text']==exp and b['code']['origin']=='indexedSnapshot','Entire numbered content is byte-identical to source including import, comment, top-level constant and trailing line')
   af=file('a.ts');note(f,76,af['localDependentFiles']==['src/b.ts'] and 'return x + 1' in af['code']['text'],'One actual dependent path and function body, not a prose header')
   page=file('big.ts',offset=1000,limit=3)['code'];lines=(view/'src/big.ts').read_text().split('\n');n=len(lines)
   page_text=''.join(f'{i}\t{lines[i-1]}\n' for i in [1000,1001,1002])
   note(f,82,page['text']==page_text and page.get('totalLines')==n and page['startLine']==1000 and page['endLine']==1002 and page.get('complete') is False,'Exact three source lines, total and selected bounds')
   past=file('a.ts',offset=9999)['code'];note(f,90,past.get('pastEnd') is True and past['text']=='' and past['endLine'] is None,'Past-end retained source is distinguished from a missing file')
   big=file('big.ts')['code'];note(f,95,big.get('complete') is False and big.get('totalLines')==n and 0<big['endLine']<n and big['text'].startswith('1\texport function big'),'Large default page is explicitly incomplete, retains source and real total')
   cfg=file('application.properties');encoded=json.dumps(cfg);keys={x['qualifiedName'] for x in cfg.get('nodes',[])}
   note(f,102,cfg.get('code',{}).get('withheld') is True and 'SUPERSECRET123' not in encoded and 'spring.datasource.password' in keys,'Actual original config sentinel absent, indexed key and explicit withheld reason present')
   syms=file('a.ts',symbolsOnly=True);names={x['name'] for x in syms['nodes']};note(f,108,'code' not in syms and {'helper','Widget'}<=names and 'return x + 1' not in json.dumps(syms),'Structured symbol map returns actual declarations, no bodies')
   lookup=call('node',symbol='helper',includeCode=True)[0];note(f,116,any(x['name']=='helper' and x['filePath']=='src/a.ts' and 'return x + 1' in x['code'].get('text','') for x in lookup['nodes']),'Exact ordinary symbol yields corresponding retained implementation')
   miss=file('does-not-exist.ts');note(f,122,miss.get('found') is False and miss['files']==[] and not miss['ambiguous'] and 'code' not in miss,'Explicit found=false and no source, not a synthetic error sentence')
   extra['file_window']={'expected_file_lines':n,'returned_last_default_line':big['endLine'],'default_source_content_bytes':len(big['text'].encode()),'protected_keys':sorted(keys),'expected_retained_source_origin':b['code'].get('origin')}
  f='symbol-lookup';stage='src/configurator/stage_apply.rs';detect='src/configurator/stage_detect.rs'
  with mcp.client(binary,db,'rust',rust,env) as call:
   def lookup(symbol,**kw):return call('node',symbol=symbol,**kw)[0]
   for line,query in [(109,'stage_apply::run'),(117,'stage_apply::run'),(126,'configurator::stage_apply::run'),(133,'crate::configurator::stage_apply::run'),(139,'configurator/stage_apply/run')]:
    rows=lookup(query)['nodes'];note(f,line,len(rows)==1 and rows[0]['name']=='run' and rows[0]['filePath']==stage and rows[0].get('declaredRustPath')=='configurator::stage_apply::run','Real exact declared module; no same-name stage_detect or unrelated file')
   runs=lookup('run');rows=runs['nodes']
   note(f,145,len(rows)>0 and all(n['name']=='run' for n in rows),'Bare run excludes other names like run_due_tasks')
   note(f,152,runs['ambiguous'] is True and {r['filePath'] for r in rows}=={stage,detect},'Both actual exact-name declarations with explicit ambiguity')
   note(f,161,lookup('stage_apply::nonexistent_fn')['nodes']==[],'Unknown qualified symbol does not fall back to another name')
   picked=lookup('run',file='stage_detect.rs',includeCode=True)['nodes'];note(f,166,len(picked)==1 and picked[0]['filePath']==detect and 'Ok(())' in picked[0]['code']['text'],'File hint narrows overloads and returns the selected declaration source')
  with mcp.client(binary,db,'ts',ts,env) as call:
   meth=call('node',symbol='Session.request')[0]['nodes'];note(f,211,len(meth)==1 and meth[0]['kind']=='method' and meth[0]['qualifiedName']=='Session::request','Dotted name targets the class method, not unrelated free function')
   both=call('node',symbol='request',includeCode=True)[0];entries=both['nodes'];note(f,218,both['ambiguous'] and {x['kind'] for x in entries}=={'function','method'} and len(entries)==2 and all(x['code'].get('text') for x in entries),'Both overloads have real file coordinates and bodies, no fabricated Markdown')
  # The legacy local signed-to-checkout reader and canonical public CLI are separate from stdio.
  legacy=cmd('view','node','--path',view,'--file','src/big.ts','--offset','1000','--limit','3')
  json_cli=json.loads(cmd('rust','node','configurator/stage_apply/run','--include-code'))
  local_wo=w/'no-retention.db';subprocess.run([binary,'--db',local_wo,'--repo','view','index',view],env=env,cwd=w,check=True,capture_output=True)
  def local(file):
    return mcp.shell([binary,'--db',local_wo,'--repo','view','node','-p',view,'--file',file],env,w).decode()
  vv=local('src/b.ts');kk=local('src/application.properties')
  extra['public_cli']={'canonical_slash_qualified':len(json_cli['nodes'])==1 and json_cli['nodes'][0]['filePath']==stage,'retained_three_line_window':page_text in legacy and f'of {n}' in legacy,'nonretained_normal_file_verified':'Source: verified checkout' in vv and 'useHelper' in vv,'nonretained_config_withheld':'withheld' in kk and 'spring.datasource.password' in kk and 'SUPERSECRET123' not in kk}
 if len(cases)!=20 or len({(c['file'],c['line'])for c in cases})!=20:raise ValueError('incomplete semantic cases')
 result={'upstream':original.base.PIN,'binary_sha256':original.base.digest(binary),'source_sha256':original.base.digest(Path(__file__)),'fixture_writer_sha256':fixture_hash,'scope':'Same pinned source setups, native semantic assertions. These are not 20 passing unchanged Markdown assertions; see raw lane independently. No arbitrary values or production secrets accessed.','cases':cases,'extra':extra}
 a.output.write_text(json.dumps(result,ensure_ascii=False,indent=2)+'\n');print(sum(c['status']=='passed' for c in cases),'/20',extra)
 if a.strict and (any(c['status']!='passed' for c in cases) or not all(extra['public_cli'].values())):raise SystemExit(1)
if __name__=='__main__':main()
