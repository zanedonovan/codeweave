"""Measure non-explore query regressions across two real builds; no synthetic SQL projection."""
import hashlib,json,os,subprocess,sys,tempfile
from pathlib import Path
def run(binary,work,historical):
    root=work/'checkout';root.mkdir(parents=True)
    name='AlphaBetaGammaDeltaEpsilonZetaEtaThetaIotaKappaLambdaMuNuXiOmicronPiRhoSigmaMarmoset'
    (root/'entry.ts').write_text('export class '+name+' {}\nexport class FooBarFooBaz {}\nexport function base64Encode(){return 1}\n'+'\n'.join('export class MarmosetDecoy'+str(i)+' {}' for i in range(12)))
    env=dict(os.environ);env.setdefault('LLVM_PROFILE_FILE',str(work/'%m-%p.profraw'))
    if historical:env['LLVM_PROFILE_FILE']=os.devnull
    cmd=[binary,'--db',work/'graph.db','--repo','r','--json']
    def call(args):
        return json.loads(subprocess.check_output([*cmd,*args],cwd=work,env=env,stderr=subprocess.PIPE,timeout=40))
    call(['index',root]);prefix='Marmoset impossibleEvidence kind:class'
    def hits(q):return [n['name'] for n in call(['query',q,'--limit','32'])['nodes']]
    return {'late_segment_present':name in hits(prefix),'decoy_names_present':len(set(hits(prefix))-{name})==12,'source_free_filters':name not in hits(prefix.replace('class','function')), 'full_exact_identity':name in hits(name),'repeated_name': 'FooBarFooBaz' in hits('FooBarFooBaz'),'raw_names':hits(prefix)}
if __name__=='__main__':
    old,new,out=map(lambda x:Path(x).resolve(),sys.argv[1:]); sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
    with tempfile.TemporaryDirectory() as w:
        v={k:{'binary_sha256':sha(b),'fixture_generator_sha256':sha(Path(__file__)),**run(b,Path(w)/k,k=='baseline')} for k,b in [('baseline',old),('current',new)]}
    out.write_text(json.dumps(v,indent=2)+'\n');print({k:{a:x for a,x in r.items() if isinstance(x,bool)} for k,r in v.items()})
