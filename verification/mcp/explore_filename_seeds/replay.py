#!/usr/bin/env python3
"""Actual paired MCP replay on local synthetic files. Reconstructed; raw prior receipts lost.
Usage: python replay.py upstream/dist/bin/codegraph.js codeweave [isolated|duplicates]
"""
from pathlib import Path
import tempfile, subprocess, sys, json, os, re, select, hashlib

up_cli=Path(sys.argv[1]).resolve(); cw_cli=Path(sys.argv[2]).resolve()
fixture=sys.argv[3] if len(sys.argv)>3 else 'duplicates'
out=Path(tempfile.mkdtemp(prefix="cw-explore-contract-"))
env=dict({k:v for k,v in os.environ.items() if not k.startswith('SPANNERCG_')},
         HOME=str(out/'home'), XDG_CONFIG_HOME=str(out/'home'), SPANNERCG_KERNEL='0',
         SPANNERCG_NO_DAEMON='1', SPANNERCG_NO_WATCH='1', SPANNERCG_WORKERS='2',
         SPANNERCG_MCP_TOOLS='explore')
(out/'home').mkdir()
files={
'packages/billing/src/widget.ts':"export function billingWidget() { return 'billing'; }\n",
'packages/reporting/src/widget.ts':"export function reportingWidget() { return 'reporting'; }\n",
'packages/billing/src/checkout.ts':"import { billingWidget } from './widget';\nexport function checkout() { return billingWidget(); }\n",
'packages/billing/src/invoice.ts':"export function invoice() { return 1; }\n",
'packages/reporting/src/export.ts':"import { reportingWidget } from './widget';\nexport function exportReport() { return reportingWidget(); }\n",
'components/src/widgetAdapter.ts':"export function widgetAdapter() { return 'adapter'; }\n",
'infra/other.ts':"export function nothingRelevant() { return null; }\n",
'lib/shortnames.ts':"export function ts() { return 'timestamp'; }\n",
'docs/intro.py':"def intro():\n    return 'intro'\n",
}
queries=['widget.ts','packages/billing/src/widget.ts','packages/reporting/src/widget.ts',
         'missing/widget.ts','widget','widgetAdapter','ts','billingWidget',
         'reportingWidget','widgetAdapter.ts','packages/billing/src/missing.ts']
if fixture == 'isolated':
 files={
 'src/widget.ts':"export function widget() { return 'unrelated'; }\n",
 'src/checkout.ts':"import { confirmCheckout } from './payment';\nexport function startCheckout(order: string) { return confirmCheckout(order); }\nexport function checkoutFlow(order: string) { return startCheckout(order); }\n",
 'src/checkout.test.ts':"import { checkoutFlow } from './checkout';\nexport function checkoutFlowTest() { return checkoutFlow('fixture'); }\nexport function checkoutFlowSpec() { return checkoutFlowTest(); }\n",
 'src/payment.ts':"export function confirmCheckout(order: string) { return checkoutPayment(order); }\nexport function checkoutPayment(order: string) { return 'confirmed:' + order; }\n",
 }
 queries=['widget.ts','src/widget.ts','payment.ts','checkout.test.ts','widget','startCheckout','checkout flow tests']
elif fixture != 'duplicates':
 raise SystemExit('fixture must be isolated or duplicates')
for side in ('upstream','native'):
 for path,s in files.items():
  p=out/side/path;p.parent.mkdir(parents=True,exist_ok=True);p.write_text(s)
(out/'fixture.json').write_text(json.dumps(files,indent=2))
(out/'fixture-kind.txt').write_text(fixture)
up_dir=out/'upstream'
native_dir=out/'native'
db=out/'codeweave.db'
def run(cmd,side):
 log=out/(side+'-index.log')
 with log.open('wb') as f:
  subprocess.run(cmd,check=True,env=env,cwd=out/side,stdout=f,stderr=subprocess.STDOUT,timeout=100)
run(['node',str(up_cli),'index','--store-source',str(up_dir)],'upstream')
run([str(cw_cli),'--db',str(db),'--repo','synthetic','index','--store-source',str(native_dir)],'native')
def rpc_run(side,cmd,cwd):
 results={}
 err=out/(side+'-stderr.log')
 with err.open('wb') as f:
  p=subprocess.Popen(cmd,cwd=cwd,env=env,stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=f,bufsize=0)
  def rpc(method,id=None,**params):
   request={'jsonrpc':'2.0','method':method,'params':params}
   if id is not None: request['id']=id
   p.stdin.write((json.dumps(request)+'\n').encode())
   if id is None: return
   while select.select([p.stdout],[],[],40)[0]:
    line=p.stdout.readline()
    if not line: raise RuntimeError('closed')
    r=json.loads(line)
    if r.get('id')==id:return r
   raise TimeoutError(method)
  try:
   rpc('initialize',1,protocolVersion='2025-11-25',capabilities={},clientInfo={'name':'fixture','version':'1'})
   rpc('notifications/initialized')
   for i,q in enumerate(queries,2):
    r=rpc('tools/call',i,name='spannercg_explore',arguments={'query':q})
    assert not r.get('error') and not r['result'].get('isError'),r
    results[q]=r
  finally:
   p.stdin.close(); p.wait(timeout=10)
 (out/(side+'.json')).write_text(json.dumps(results,indent=2,ensure_ascii=False))
 return results
u=rpc_run('upstream',['node',str(up_cli),'serve','--mcp','--no-watch','--path',str(up_dir)],up_dir)
c_base=[str(cw_cli),'--db',str(db),'--repo','synthetic','serve','--mcp']
r=rpc_run('native-md',c_base+['--response-format','markdown'],native_dir)
j=rpc_run('native-json',c_base,native_dir)
paths=lambda data: re.findall(r'(?m)^\*\*`([^`]+)`\*\*',data['result']['content'][0]['text'])
matrix={}
for q in queries:
 nodes=json.loads(j[q]['result']['content'][0]['text'])['nodes']
 row={'upstream':paths(u[q]),'native':paths(r[q]),'nativeEvidence':[{'path':n['filePath'],'symbol':n['name'],'entryEvidence':n.get('entryEvidence')} for n in nodes]}
 matrix[q]=row
 print(q)
 print(' U',row['upstream'])
 print(' N',row['native'])
 print(' weak files',sorted({n['path'] for n in row['nativeEvidence'] if n['entryEvidence']=='weakLexical'}))
(out/'matrix.json').write_text(json.dumps(matrix,indent=2,ensure_ascii=False))
(out/'versions.json').write_text(json.dumps({'nativeSha256':hashlib.sha256(cw_cli.read_bytes()).hexdigest(),'upstreamCli':str(up_cli)},indent=2))
print('RECEIPT',out)
