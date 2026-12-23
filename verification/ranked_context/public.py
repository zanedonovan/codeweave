"""Explore two actual indexed fixture trees over CLI and negotiated stdio. No checkout fallback."""
from pathlib import Path
import argparse, hashlib, importlib.util, json, os, shutil, sqlite3, subprocess, tempfile
HERE = Path(__file__).resolve().parent
CLIENT = HERE.parent / 'quality/public_mcp.py'
spec = importlib.util.spec_from_file_location('public_mcp', CLIENT)
clients = importlib.util.module_from_spec(spec); spec.loader.exec_module(clients)
Q = 'dispatch proceed handleLogging LoggingInterceptor BridgeInterceptor CacheInterceptor RetryInterceptor ResponseFormatter'
SPARE = Q+' authenticate encode AuthInterceptor Codec JsonCodec'
def digest(path): return hashlib.sha256(path.read_bytes()).hexdigest()
def compact(v):return json.dumps(v,ensure_ascii=False,separators=(',',':')).encode()
def texts(view,file):
    return ''.join(n['code'].get('text','') for n in view['nodes'] if n['filePath'].endswith('/'+file+'.ts'))
def formats(view,file):
    return [n['code'] for n in view['nodes'] if n['filePath'].endswith('/'+file+'.ts') and n['code'].get('presentation')]
def run(cli,fixtures,out):
    evidence={'cli_sha256':digest(cli),'harness_sha256':{str(p.relative_to(HERE.parent)):digest(p) for p in (Path(__file__).resolve(),CLIENT)},'fixture_sha256':{},'responses':{},'assertions':{}}
    def check(label,ok):
        assert label not in evidence['assertions']
        evidence['assertions'][label]=bool(ok)
    for part in ('ranking','adaptive'):
        root=fixtures/part
        paths=sorted(p for p in root.rglob('*') if p.is_file())
        if len(paths)!={'ranking':2,'adaptive':10}[part]:raise ValueError('unexpected source fixture inventory')
        evidence['fixture_sha256'].update({str(p.relative_to(fixtures)):digest(p) for p in paths})
    # Do not qualify a different fixture tree or accidentally mix two executables.
    receipt=json.loads((fixtures/'original.json').read_text())
    if receipt['fixture_sha256']!=evidence['fixture_sha256'] or receipt['binary_sha256']!=evidence['cli_sha256'] or receipt['upstream']!='0be8aa41994daa80a3f2262bed4c6ff12dc4494b':
        raise ValueError('paired fixture or candidate identity mismatch')
    with tempfile.TemporaryDirectory() as temp:
        t=Path(temp); log=t/'stderr';src=t/'project';env=os.environ.copy()
        env.setdefault('LLVM_PROFILE_FILE',str(t/'public-%m-%p.profraw'))
        env.pop('SPANNERCG_ADAPTIVE_EXPLORE',None)
        cli_base=[str(cli),'--db',str(t/'context.sqlite'),'--repo','rank-repo']
        def command(args,child_env=env):
            with log.open('ab') as err:return subprocess.check_output(cli_base+args,cwd=t,env=child_env,stderr=err,text=True,timeout=60)
        def load(part):
            if src.exists():shutil.rmtree(src)
            shutil.copytree(fixtures/part,src)
        def sync(retain=True):command(['sync',str(src)]+(['--store-source'] if retain else []))
        def probe(label,q,maximum=12,enabled=True):
            flags=env.copy()
            if not enabled:flags['SPANNERCG_ADAPTIVE_EXPLORE']='0'
            with clients.session(cli_base+['serve','--mcp','--tools','explore,node,search'],flags,t,log) as (s,tools,protocol):
                text=s.tool('explore',{'query':q,'maxFiles':maximum});view=json.loads(text)
                local=json.loads(command(['explore',q,'--max-files',str(maximum),'-j'],flags))
            check(label+' CLI = SDK',local==view)
            length=len(compact(view))
            check(label+' budgets',length<=view['outputByteBudget'] and len(text.encode())<=view['outputByteBudget'] and view['sourceBytes']==sum(len(n['code'].get('text','').encode()) for n in view['nodes']))
            evidence['responses'][label]={'bytes':length,'sourceBytes':view['sourceBytes'],'revisions':view['revisions'],'confidence':view['confidence'],'spine':view.get('adaptiveSpineSites',[]),'presentations':{n['filePath']:n['code']['presentation'] for n in view['nodes'] if 'presentation' in n['code']},'protocol':protocol}
            return view
        load('ranking');sync()
        high=probe('corroborated','capture intro onboarding screen flat object')
        entry=[n for n in high['nodes'] if n.get('entryEvidence')]
        check('corroborated ahead of common exact FLAT',entry and entry[0]['name']=='CaptureIntroScreen' and entry[0]['entryEvidence']=='multipleNameTerms' and high['confidence']=='high' and high['nextAction'] is None)
        low=probe('weak','flat object thing');check('weak has honest next action',low['confidence']=='low' and bool(low['nextAction']))
        precise=probe('precise','CaptureIntroScreen');check('exact survives',precise['confidence']=='high' and precise['nodes'][0].get('entryEvidence')=='distinctiveExact' and precise['nextAction'] is None)
        miss=probe('no result','ThereIsNoSuchSymbol');check('no manufactured answer',not miss['nodes'] and miss['confidence']=='low')
        load('adaptive');sync(); on=probe('adaptive',Q);off=probe('disabled',Q,enabled=False)
        nodes={n['id']:n for n in on['nodes']}
        links=[(nodes[e['from']]['name'],nodes[e['to']]['name'],e['line'],e['column']) for e in on.get('adaptiveSpineSites',[])]
        check('two exact on-source call sites',links==[('dispatch','proceed',6,11),('proceed','handleLogging',13,11)])
        for k in ('bridge','cache','retry'):
            f=k+'-interceptor';marker=k.upper()+'_BODY_MARKER'
            check(k+' bodies absent + signatures present',marker not in texts(on,f) and any(c['presentation']=='signatures' and any(m['name']=='intercept' and m['signature'] for m in c.get('members',[])) for c in formats(on,f)))
            check(k+' opt-out restores bytes',marker in texts(off,f) and not formats(off,f))
        check('distinct formatter full','FORMATTER_BODY_MARKER' in texts(on,'response-formatter') and not formats(on,'response-formatter'))
        check('on-spine logging full','LOGGING_BODY_MARKER' in texts(on,'logging-interceptor') and not formats(on,'logging-interceptor'))
        check('smaller retained source, not a token claim',0<on['sourceBytes']<off['sourceBytes'])
        spare=probe('named exceptions',SPARE,15)
        check('named unique callable spared','AUTH_BODY_MARKER' in texts(spare,'auth-interceptor') and not formats(spare,'auth-interceptor'))
        check('base-method body only','CODEC_BASE_MARKER' in texts(spare,'codec') and 'XML_BODY_MARKER' not in texts(spare,'codec') and any(c['presentation']=='focused' for c in formats(spare,'codec')))
        shared=probe('shared method',Q+' intercept')
        check('ambiguous method name not exemption','BRIDGE_BODY_MARKER' not in texts(shared,'bridge-interceptor') and bool(formats(shared,'bridge-interceptor')))
        # Negative database controls on disposable backups only. Never count them
        # as source fixture pairs or allow them to manufacture a positive spine.
        published=Path(cli_base[2])
        for table in ('virtual_site','contract_site','no_publication','missing_column'):
            copy=t/(table+'.sqlite')
            with sqlite3.connect(published) as a, sqlite3.connect(copy) as b:
                a.backup(b); site=on['adaptiveSpineSites'][0]
                key=('rank-repo',site['from'],site['to'],site['line'],site['column'])
                if table in ('virtual_site','contract_site'):
                    provenance=b.execute('SELECT provenance FROM edge WHERE repo=? AND src=? AND dst=? AND line=? AND col=?',key).fetchall()
                    if provenance!=[('heuristic',)]: raise ValueError('negative qualifier requires one heuristic site')
                    b.execute('INSERT INTO '+table+'(repo,src,dst,line,col) VALUES (?,?,?,?,?)',key)
                elif table=='no_publication':
                    assert b.execute('DELETE FROM qualified_call_publication WHERE repo=?',(key[0],)).rowcount==1
                else:
                    assert b.execute('UPDATE edge SET col=NULL WHERE repo=? AND src=? AND dst=? AND line=? AND col=?',key).rowcount==1
            cli_base[2]=str(copy)
            try:
                negative=probe('controlled '+table,Q)
                check(table+' cannot prove a call spine',not negative.get('adaptiveSpineSites') and 'BRIDGE_BODY_MARKER' in texts(negative,'bridge-interceptor'))
            finally:cli_base[2]=str(published)
        # A foreign type with same spelling cannot qualify the original family.
        decoy=src/'src/unrelated.ts';decoy.write_text('export interface Interceptor { different(): string; }\n');sync()
        ambiguous=probe('ambiguous base',Q)
        check('duplicate type keeps bodies',not formats(ambiguous,'bridge-interceptor') and 'BRIDGE_BODY_MARKER' in texts(ambiguous,'bridge-interceptor'))
        decoy.unlink()
        (src/'src/dispatcher.ts').write_text((src/'src/dispatcher.ts').read_text().replace('return exemplar.handleLogging();', "return 'ok';"))
        sync();broken=probe('missing dispatch',Q)
        check('no edge means no suppression',not broken.get('adaptiveSpineSites') and 'BRIDGE_BODY_MARKER' in texts(broken,'bridge-interceptor') and on['revisions']!=broken['revisions'])
        load('adaptive'); (src/'application.yml').write_text('DisplayField: harmless-config-value-Q17\n')
        sync();protected=probe('protected','DisplayField')
        check('protected value withheld from navigation',b'harmless-config-value-Q17' not in compact(protected) and any(n['filePath'].endswith('application.yml') for n in protected['nodes']))
        sync(False);missing=probe('no retained source',Q)
        check('no source no skeleton',missing['sourceBytes']==0 and not missing.get('adaptiveSpineSites') and not any(n['code'].get('available') or n['code'].get('members') for n in missing['nodes']))
        check('tool log omits private marker','harmless-config-value-Q17' not in log.read_text())
    check('binary unchanged',evidence['cli_sha256']==digest(cli))
    evidence['pass']=all(evidence['assertions'].values())
    out.write_text(json.dumps(evidence,indent=2)+'\n')
    print(f"{sum(evidence['assertions'].values())}/{len(evidence['assertions'])}",[k for k,v in evidence['assertions'].items() if not v])
    return evidence['pass']
if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('binary',type=Path);p.add_argument('fixtures',type=Path);p.add_argument('output',type=Path);a=p.parse_args()
    raise SystemExit(0 if run(a.binary.resolve(),a.fixtures.resolve(),a.output.resolve()) else 1)
