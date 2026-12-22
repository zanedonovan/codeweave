#!/usr/bin/env python3
"""Replay ALL original bodies in selected complete resolution describes. A failed assertion stays failed."""
import argparse,hashlib,importlib.util,json,re,shutil,subprocess,tempfile
from pathlib import Path
HERE=Path(__file__).resolve().parent
spec=importlib.util.spec_from_file_location('portable_bodies_run',HERE.parent/'portable_bodies/run.py')
portable=importlib.util.module_from_spec(spec);spec.loader.exec_module(portable)
FILES=('resolution',)
ALIASES=('../src/resolution/name-matcher','../src/resolution/import-resolver','../src/resolution/frameworks','../src/resolution','../src/db/queries','../src/db','../src')
def bind(sites,ref,rust):
    names={(c['file'],c['title']) for c in sites}
    if len(names)!=len(sites) or set(rust)!=names or set(ref)!=names:
        raise ValueError('missing, duplicate or unselected original body')
    out=[]
    for c in sites:
        k=c['file'],c['title']
        def row(r):
            item=r[k];status=item['status']
            if status=='passed':return {**item,'phase':'body_asserted'}
            message=item.get('failure','')
            if 'NATIVE_INDEX_REFUSED:' in message:return {**item,'phase':'native_index_refused_before_assertions'}
            if 'AssertionError:' not in message and 'expect(' not in message:
                raise ValueError('unclassified non-assertion body failure: '+message)
            return {**item,'phase':'body_assertion_failed'}
        out.append(dict(c,reference=row(ref),rust=row(rust)))
    return out

def report(up,binary):
    pinned=portable.pinned_tests(up,portable.PIN,FILES)
    sites=json.loads(subprocess.check_output(['node',HERE/'sites.cjs',up]))
    manifest=json.loads((HERE/'body_manifest.json').read_text())
    if sites!=manifest:raise ValueError('static declaration or enclosing suite changed')
    cases=sites['cases'];assert len(cases)==70 and len(sites['groups'])==17
    pattern='^Resolution Module (?:'+'|'.join(re.escape(s) for s in sites['groups'])+') '
    if len({s['title'] for s in cases})!=len(cases):raise ValueError('duplicate original declaration')
    with tempfile.TemporaryDirectory() as work:
        base=Path(work);exe=base/'codeweave';shutil.copy2(binary,exe)
        kw=dict(require_assertions=True,pattern=pattern,expected_count=len(cases),adapter_path=HERE/'adapter.mjs',alias_names=ALIASES)
        ref=portable.lane(base,up,exe,False,pinned,**kw);rust=portable.lane(base,up,exe,True,pinned,**kw)
        if portable.pinned_tests(up,portable.PIN,FILES)!=pinned:raise ValueError('upstream changed')
        result=bind(cases,ref,rust)
        return dict(upstream=portable.PIN,binary_sha256=portable.digest(exe),adapter_sha256=portable.digest(HERE/'adapter.mjs'),
                runner_sha256=portable.digest(HERE/'run.py'),lane_sha256=portable.digest(Path(portable.__file__)),manifest_sha256=portable.digest(HERE/'body_manifest.json'),
                selection_sha256=portable.digest(HERE/'sites.cjs'),source_sha256=hashlib.sha256(pinned['resolution']).hexdigest(),groups=sites['groups'],
                scope='Unmodified resolution.test.ts: 17 complete static describe groups; actual Codeweave CLI index and callers, native stored node/edge facts. No resolver in JS. Does not verify TS TypeScript-internal resolver APIs, arbitrary JavaScript types or other suites.',total=len(cases),
                reference_passed=sum(x['reference']['status']=='passed' for x in result),native_passed=sum(x['rust']['status']=='passed' for x in result),cases=result)
def main():
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('upstream',type=Path);p.add_argument('binary',type=Path);p.add_argument('out',type=Path);p.add_argument('--strict',action='store_true');a=p.parse_args()
    r=report(a.upstream.resolve(),a.binary.resolve());a.out.write_text(json.dumps(r,indent=2,ensure_ascii=False)+'\n');print({k:r[k] for k in ('reference_passed','native_passed','total')})
    if r['reference_passed']!=r['total'] or (a.strict and r['native_passed']!=r['total']):raise SystemExit(1)
if __name__=='__main__':main()
