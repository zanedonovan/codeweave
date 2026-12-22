#!/usr/bin/env python3
"""Perturb only genuine native *responses* to demonstrate which original predicates discriminate."""
import argparse,hashlib,json,os,subprocess,sys,tempfile
from pathlib import Path
from run_phase8 import HERE,measure
EXTRACT='''#!/usr/bin/env python3
import json,os,subprocess,sys
data=sys.stdin.buffer.read(); req=json.loads(data)
out=json.loads(subprocess.check_output([os.environ['REAL_PHASE8_SUBJECT']],input=data))
if req['op']=='extract' and 'facts' in out:
    x=out['facts'];x['references']=[r for r in x['references'] if r['referenceKind'] not in ('instantiates','decorates')]
print(json.dumps(out))
'''
GRAPH='''#!/usr/bin/env python3
import json,os,sqlite3,subprocess,sys
from pathlib import Path
argv=sys.argv[1:]; p=subprocess.run([os.environ['REAL_PHASE8_SUBJECT'],*argv],stdout=subprocess.PIPE)
if p.returncode:sys.stdout.buffer.write(p.stdout);sys.exit(p.returncode)
x=json.loads(p.stdout);op=argv[4]
if op in ('callers','callees'): x['nodes']=[]
if op=='impact' and x.get('root'):
    # Model a structural-containment error using the actual archive, not hardcoded class names.
    db=sqlite3.connect(Path(argv[1]).resolve().as_uri()+'?mode=ro',uri=True)
    for (row,) in db.execute("SELECT n.data FROM edge e JOIN node n ON n.repo=e.repo AND n.id=e.src WHERE e.repo=? AND e.dst=? AND e.kind='contains'",(argv[3],x['root']['id'])):
        x['nodes'].append(json.loads(row))
    db.close()
print(json.dumps(x))
'''
def main():
    p=argparse.ArgumentParser(description=__doc__);p.add_argument("--probe",type=Path,required=True)
    p.add_argument("--cli",type=Path,required=True);p.add_argument("--upstream",type=Path,required=True)
    p.add_argument("--out",type=Path,required=True);a=p.parse_args()
    measured={}
    for profile,body,subject in (("extract",EXTRACT,a.probe),("graph",GRAPH,a.cli)):
        with tempfile.TemporaryDirectory() as work:
            exe=Path(work)/"perturbed";exe.write_text(body);exe.chmod(0o700)
            original=os.environ.get('REAL_PHASE8_SUBJECT')
            os.environ['REAL_PHASE8_SUBJECT']=str(subject.resolve())
            try: raw=measure(a.upstream.resolve(),exe,profile)
            finally:
                if original is None:del os.environ['REAL_PHASE8_SUBJECT']
                else:os.environ['REAL_PHASE8_SUBJECT']=original
        fails=[c['title'] for c in raw['cases'] if c['rust']['status']=='failed']
        if raw['reference_passed']!=raw['total'] or not fails:raise ValueError("unobserved perturbation")
        if profile=='graph' and (not any('instantiation' in q for q in fails) or not any('sibling' in q for q in fails)):
            raise ValueError(f"missing named counterexamples: {fails}")
        with subject.open("rb") as f:actual=hashlib.file_digest(f,"sha256").hexdigest()
        measured[profile]={"actual_binary_sha256":actual,"wrapper_sha256":raw['binary_sha256'],
                           "total":raw['total'],"reference_passed":raw['reference_passed'],
                           "perturbed_passed":raw['native_passed'],"discriminating_cases":fails}
    a.out.write_text(json.dumps({"scope":"Bridge sensitivity controls on real returned data. Not subject-program source mutants or unperturbed results.",
                                "profiles":measured},indent=2,ensure_ascii=False)+"\n")
if __name__=="__main__":main()
