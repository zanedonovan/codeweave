"""Public CLI witnesses with literal vs corrected source, warm/fresh/no-op and compiler-precedence controls."""
import hashlib,json,os,sqlite3,subprocess,sys,tempfile
from pathlib import Path
from evidence import H,BASE,original,corrected,put,sha
def field(k,b):
    def var(n):return bytes([n])if n<128 else bytes([(n%128)+128])+var(n//128)
    return var(k*8+2)+var(len(b))+b
def measure(old,new,stage):
    source='shop/OrderService.java';raw=original();fixed=corrected()
    legacy=('cancel','onApplicationEvent','shop/LegacyListener.java')
    annotation={('ship','afterShipped','shop/TxListener.java'),('ship','onShipped','shop/ShippingListener.java'),('ship','audit','shop/AuditListener.java')}
    with tempfile.TemporaryDirectory()as d:
        w=Path(d);p=w/'src';db=w/'warm.db'
        def cmd(exe,path,*args):
            env=dict(os.environ)
            if exe==old:env['LLVM_PROFILE_FILE']='/dev/null'
            return json.loads(subprocess.check_output([exe,'--repo','r','--json','--db',path,*args],env=env,timeout=60))
        def sites(exe,path):
            result={}
            with sqlite3.connect(path.as_uri()+'?mode=ro',uri=True)as cx:
                rows={i:(n,pa)for i,n,pa in cx.execute("select id,name,path from node where repo='r'")}
                for caller in ['ship','cancel']:
                    ans=cmd(exe,path,'node',caller,'--file',source);assert not ans['truncated'] and not ans['ambiguous'];[src]=ans['nodes']
                    edges=src['callees']['edges'];assert not src['callees']['truncated']
                    for e in edges:
                        a,b=e['from']['id'],e['to']['id'];n,dest=rows[b];q=(caller,n,dest)
                        if dest.startswith('shop/') and n in ('audit','onShipped','afterShipped','onApplicationEvent'):
                            assert a==src['id'] and e['kind']=='calls'
                            [m]=[json.loads(x[0]) for x in cx.execute("""select json_extract(j.value,'$.metadata') from file f,json_each(f.data,'$.edges') j where f.repo='r' and f.path=? and json_extract(j.value,'$.source')=? and json_extract(j.value,'$.target')=? and json_extract(j.value,'$.metadata.synthesizedBy')='spring-event'""",(source,a,b))]
                            assert q not in result;result[q]=(a,b,e['line'],e['column'],m)
            return result
        def public(v):return [dict(caller=k[0],handler=k[1],file=k[2],edge=e)for k,e in sorted(v.items())]
        put(p,raw);a=cmd(old,db,'index',p);prior=sites(old,db);assert set(prior)==annotation|{legacy}
        b=cmd(new,db,'sync',p);up=sites(new,db);fresh=w/'fresh.db';c=cmd(new,fresh,'index',p);now=sites(new,fresh)
        assert set(now)==annotation
        for k,r in now.items():
            assert prior[k][:4]==r[:4] and r[4]['listenerContract']=='annotated-payload' and r[4]['registrationVerified'] is False and r[4]['deliveryVerified'] is False
        if not stage:assert b['published'] and b['extracted']==len(raw) and b['revision']==c['revision']!=a['revision'] and now==up and not any(b['sourceChanges'].get(k)for k in('added','modified','removed'))
        no=cmd(new,fresh,'sync',p);assert not no['published'] and no['extracted']==0
        controls={}
        def compare(label,expected,scip=False):
            args=['--scip',str(w/'overlay.scip')] if scip else []
            cmd(new,fresh,'sync',p,*args,*(['--no-scip-guard'] if label=='compiler_overlay_removed' else []));v=sites(new,fresh);ind=w/(label+'.db');cmd(new,ind,'index',p,*args)
            assert v==sites(new,ind) and set(v)==expected,(label,public(v))
            for k,e in v.items():assert e[4]['listenerContract']==('ApplicationListener<ApplicationEvent subtype>' if k==legacy else 'annotated-payload')
            controls[label]=[list(k)for k in sorted(v)];return v
        def overlay(path):
            data=(p/path).read_bytes();doc=field(1,path.encode())+field(5,data)+bytes([6<<3,1]);(w/'overlay.scip').write_bytes(field(2,doc))
        put(p,fixed);pos=compare('corrected',annotation|{legacy})
        overlay('shop/DomainEvent.java');compare('compiler_owns_intermediary',annotation,True)
        compare('compiler_overlay_removed',annotation|{legacy})
        put(p,{'shop/DomainEvent.java':BASE.replace('org.springframework.context.ApplicationEvent','other.ApplicationEvent')});compare('wrong_base',annotation)
        (p/'shop/DomainEvent.java').unlink();compare('removed_base',annotation)
        put(p,{'unrelated/src/shop/DomainEvent.java':BASE});compare('other_module_only',annotation);put(p,fixed);compare('duplicate_base',annotation)
        (p/'unrelated/src/shop/DomainEvent.java').unlink();readded=compare('restored',annotation|{legacy});assert readded==pos
        return dict(previous_sha256=sha(old),candidate_sha256=sha(new),transport_sha256={k:sha(H/k)for k in ['evidence.py','public.py']},fixture_sha256={k:hashlib.sha256(v.encode()).hexdigest()for k,v in raw.items()},corrected_sha256={k:hashlib.sha256(v.encode()).hexdigest()for k,v in fixed.items()},stage=stage,epochs=[{k:x[k]for k in('revision','extracted','reused','published')}for x in(a,b,c,no)],previous=public(prior),upgraded=public(up),fresh=public(now),corrected=public(pos),controls=controls,scope='Possible source dispatch, not container registration or observed delivery. The compiler-precedence control is a synthetic document with exact original source bytes, not a claimed Java SCIP producer.')
if __name__=='__main__':
    old,new,out=map(lambda a:Path(a).resolve(),sys.argv[1:4]);v=measure(old,new,'--stage'in sys.argv[4:]);out.write_text(json.dumps(v,indent=2)+'\n');print(v['epochs'],list(v['controls']))
