"""Public CLI and default stdio against a real index; never transforms a counted original assertion."""
import argparse,hashlib,importlib.util,json,os,subprocess,tempfile
from pathlib import Path
HERE=Path(__file__).resolve().parent
CLIENT=HERE.parent/'quality/public_mcp.py'
def digest(p):return hashlib.sha256(Path(p).read_bytes()).hexdigest()
def run(cli,out):
    tests={}; receipts={}; initial=digest(cli)
    def check(name,v):tests[name]=bool(v)
    with tempfile.TemporaryDirectory() as w:
        w=Path(w);src=w/'repo';src.mkdir();db=w/'archive.sqlite';env=dict(os.environ);env.setdefault('LLVM_PROFILE_FILE',str(w/'coverage-%m-%p.profraw'))
        args=[cli,'--db',db,'--repo','task','--json']
        def command(ops,fail=False):
            r=subprocess.run([*args,*ops],cwd=w,capture_output=True,env=env,timeout=40)
            assert bool(r.returncode)==fail,(ops,r.stderr.decode()[:150]);return r.stderr.decode() if fail else r.stdout.decode()
        def ctx(query,*options):return json.loads(command(['context',query,*options]))
        def texts(r):return '\n'.join(s for n in r['nodes'] if (s:=n.get('code',{}).get('text','')))
        def ident(n):return (n['repo'],n['id'])
        payment=src/'logic.ts'
        payment.write_text('export function settle(invoice:number){\n  // retained probe marker PROBE_ALPHA and ```` on the same line\n  return invoice+1;\n}\nexport function debit(invoice:number){return settle(invoice)}\nexport function submit(invoice:number){return debit(invoice)}\n')
        props=src/'application.yml';props.write_text('privateRoot:\n  colour: not-a-secret-fixture-v19\n')
        command(['index',src])
        no=ctx('settle');check('default no checkout read',no['entryPoints'] and not texts(no) and all(n.get('code',{}).get('reason')=='source not retained' for n in no['nodes']))
        command(['sync',src,'--store-source'])
        q=ctx('settle','--depth','2');nodes={ident(n):n for n in q['nodes']};roots={ident(k) for k in q['entryPoints']}
        check('positive named seed with real evidence',any(n['name']=='settle' and ident(n) in roots for n in q['nodes']))
        check('all edge endpoints survive',bool(q['edges']) and all(ident(e['from']) in nodes and ident(e['to']) in nodes for e in q['edges']))
        links={(nodes[ident(e['from'])]['name'],nodes[ident(e['to'])]['name'],e['kind'],e.get('line')) for e in q['edges']}
        check('two source-backed call sites',('debit','settle','calls',5) in links and ('submit','debit','calls',6) in links)
        check('real cited retained text','PROBE_ALPHA' in texts(q) and any(n['filePath']=='logic.ts' and n.get('code',{}).get('startLine')==1 for n in q['nodes']))
        gone=ctx('settle','--depth','0');check('depth zero omits neighbors',not gone['edges'] and all(ident(n) in {ident(k) for k in gone['entryPoints']} for n in gone['nodes']))
        check('maxNodes=0/1',not ctx('settle','--max-nodes','0')['nodes'] and len(ctx('settle','--max-nodes','1')['nodes'])==1)
        check('no code means no emitted source',not texts(ctx('settle','--no-code')) and 'PROBE_ALPHA' not in command(['context','settle','--no-code','--markdown']))
        for lim in [0,20,98]:
            v=ctx('settle','--max-code-blocks','1','--max-code-block-size',str(lim))
            check('block count and UTF8 byte ceiling '+str(lim),sum(bool(n.get('code',{}).get('text')) for n in v['nodes'])<=1 and all(len(n.get('code',{}).get('text','').encode())<=lim for n in v['nodes']))
        for opt,val,max_ in [('--max-nodes','33','32'),('--depth','3','2'),('--max-code-blocks','9','8'),('--max-code-block-size','4097','4096')]:
            check('reject excessive '+opt,max_ in command(['context','settle',opt,val],fail=True))
        md=command(['context','settle','--markdown']);check('fence and valid source label', '`````typescript' in md and 'logic.ts:1' in md and 'PROBE_ALPHA' in md)
        check('description format parity','Checkout bug: Cart total'==ctx('Checkout bug','--description','Cart total')['query'])
        check('safe untrusted query markup','&lt;demo&gt;' in command(['context','<demo>','--markdown']))
        for needle in ['privateRoot','colour']:
            raw=ctx(needle);md=command(['context',needle,'--markdown']);check('protected key no contents '+needle,'not-a-secret-fixture-v19' not in json.dumps(raw)+md and any(n.get('code',{}).get('reason')=='configuration values withheld' for n in raw['nodes']))
        check('unknown and empty no false roots',all(not ctx(s)['entryPoints'] and not ctx(s)['edges'] and not ctx(s)['nodes'] for s in ['','zz_no_fixture_symbol']))
        payment.write_text(payment.read_text().replace('PROBE_ALPHA','UNINDEXED_NEW'))
        check('dirty checkout ignored',texts(ctx('settle'))==texts(q) or ('UNINDEXED_NEW' not in texts(ctx('settle')) and 'PROBE_ALPHA' in texts(ctx('settle'))))
        helper=importlib.util.spec_from_file_location('client',CLIENT);m=importlib.util.module_from_spec(helper);helper.loader.exec_module(m)
        with subprocess.Popen([*args,'serve','--mcp'],stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=subprocess.DEVNULL,bufsize=0,env=env) as proc:
            s=m.Session(proc);s.send('initialize',{'protocolVersion':'2025-11-25','capabilities':{},'clientInfo':{'name':'context-check','version':'1'}});s.send('notifications/initialized',{},True)
            tools={t['name'] for t in s.send('tools/list',{})['tools']};check('no default context grant',tools=={'spannercg_explore'})
            result=s.send('tools/call',{'name':'spannercg_explore','arguments':{'query':'settle'}});expl=json.loads(result['content'][0]['text'])
            check('existing MCP sees same published seed/revision',expl['revision']==q['revision'] and any(n['name']=='settle' and ident(n) in roots for n in expl['nodes']))
            proc.stdin.close();proc.wait(timeout=10)
        sibling=w/'sibling';sibling.mkdir();(sibling/'other.ts').write_text('export function settle(){return "SIBLING_SOURCE_MARKER"}')
        other=[cli,'--db',db,'--repo','sibling','--json'];subprocess.run([*other,'index',sibling,'--store-source'],cwd=w,env=env,capture_output=True,check=True)
        other_r=json.loads(subprocess.check_output([*other,'context','settle'],env=env,cwd=w))
        check('same-spelling sibling projected only on explicit selection','SIBLING_SOURCE_MARKER' in texts(other_r) and 'SIBLING_SOURCE_MARKER' not in texts(ctx('settle')) and all(ident(n)[0]=='task' for n in ctx('settle')['nodes']))
        unscoped=subprocess.run([cli,'--db',db,'context','settle'],env=env,cwd=w,capture_output=True);check('ambiguous database needs repo',unscoped.returncode!=0 and 'select a repo' in unscoped.stderr.decode())
        before=q['revision'];command(['sync',src,'--store-source']);fresh=ctx('settle')
        check('sync changes cited revision and source',fresh['revision']!=before and 'UNINDEXED_NEW' in texts(fresh) and 'PROBE_ALPHA' not in texts(fresh))
        # Same output limits on a real symbol-dense source with escaped Unicode.
        (src/'packing.ts').write_text('\n'.join('export function marker'+str(i)+'(){return "'+('雪/\\"'*120)+'"}' for i in range(50)))
        (src/'large.ts').write_text('export function bigFixture(){return 1}\n'+'/*'+'x'*262144+'*/')
        command(['sync',src,'--store-source']);packed=ctx('marker','--max-code-blocks','8','--max-code-block-size','4096');size=len(command(['context','marker','--max-code-blocks','8','--max-code-block-size','4096']).encode())-1
        check('real UTF-8 compact result bounded',0<len(packed['nodes']) and size<=25000 and packed['truncated'])
        check('oversize file explicit withheld disposition',any(n.get('code',{}).get('reason')=='indexed file exceeds context source limit' for n in ctx('bigFixture')['nodes']))
        command(['sync',src,'--no-store-source']);revoked=ctx('settle');check('retention revocation','UNINDEXED_NEW' not in texts(revoked) and not texts(revoked))
        receipts=dict(retained_revision=before,modified_revision=fresh['revision'],root_count=len(roots),named_edges=sorted([list(x) for x in links if x[2]=='calls']),bounded_json_bytes=size)
    check('unchanged binary',digest(cli)==initial)
    out.write_text(json.dumps(dict(binary_sha256=initial,harness_sha256=digest(__file__),client_sha256=digest(CLIENT),checks=tests,observed=receipts,passed=all(tests.values())),indent=2)+'\n')
    print(sum(tests.values()),len(tests),[k for k,v in tests.items() if not v]);return all(tests.values())
if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('binary',type=Path);p.add_argument('out',type=Path);a=p.parse_args();raise SystemExit(0 if run(a.binary.resolve(),a.out.resolve()) else 1)
