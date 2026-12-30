#!/usr/bin/env python3
"""Usage: python check_contract.py isolated_run_directory duplicates_run_directory"""
from pathlib import Path
import json,sys
def read(p):
 d=Path(p)
 matrix=json.loads((d/'matrix.json').read_text())
 nodes={q:json.loads(v['result']['content'][0]['text']) for q,v in json.loads((d/'native-json.json').read_text()).items()}
 return matrix,nodes
i,ij=read(sys.argv[1]); d,dj=read(sys.argv[2])
failed=[];passed=[]
def check(name,condition):
 print(('PASS ' if condition else 'FAIL ')+name)
 (passed if condition else failed).append(name)
def paths(m,q):return set(m[q]['native'])
def names(j,q,p):return {n['name'] for n in j[q]['nodes'] if n['filePath']==p}
def call(j,q,caller,callee):
 ids={n['id']:n['name'] for n in j[q]['nodes']}
 return any(e['kind']=='calls' and ids.get(e['from']['id'])==caller and ids.get(e['to']['id'])==callee for e in j[q]['edges'])
for q in ('widget.ts','src/widget.ts'):
 check(q+' retains disconnected exact file only',paths(i,q)=={'src/widget.ts'})
 check(q+' no unrelated seed nodes',all(n['filePath']=='src/widget.ts' for n in ij[q]['nodes']))
check('payment.ts retains payment, no unrelated widget',
      'src/payment.ts' in paths(i,'payment.ts') and 'src/widget.ts' not in paths(i,'payment.ts'))
check('checkout.test.ts retains real test + flow, no unrelated widget',
      paths(i,'checkout.test.ts')=={'src/checkout.ts','src/checkout.test.ts','src/payment.ts'})
for q in ('widget','startCheckout','checkout flow tests'):
 check(q+' control preserves file groups',paths(i,q)==set(i[q]['upstream']))
billing='packages/billing/src/widget.ts'; reporting='packages/reporting/src/widget.ts'
adapter='components/src/widgetAdapter.ts'; short='lib/shortnames.ts'
for q in ('widget.ts',billing,reporting,'missing/widget.ts'):
 check(q+' both repeated basename definitions retained',{billing,reporting}<=paths(d,q))
 check(q+' meaningful stem / adapter retained',adapter in paths(d,q))
 check(q+' actual short identifier ts() retained','ts' in names(dj,q,short))
for q in (billing,reporting):
 check(q+' exact full path stays first',d[q]['native'][0]==q)
check('widgetAdapter exact symbol control',paths(d,'widgetAdapter')=={adapter})
check('bare ts identifier not removed','ts' in names(dj,'ts',short))
check('connected billing caller remains',call(dj,'billingWidget','checkout','billingWidget'))
check('connected reporting caller remains',call(dj,'reportingWidget','exportReport','reportingWidget'))
print(f'{len(passed)} pass, {len(failed)} fail')
sys.exit(bool(failed))
