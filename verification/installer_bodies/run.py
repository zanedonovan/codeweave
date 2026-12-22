"""Fixed real original body inventory; unknown and unasserted raw outcomes are never credited."""
from pathlib import Path
import argparse,hashlib,importlib.util,json,os,re,subprocess,tempfile
HERE=Path(__file__).resolve().parent
def sha(x):return hashlib.sha256(x).hexdigest()
def file_sha(p):
    with p.open('rb') as f:return hashlib.file_digest(f,'sha256').hexdigest()
SOURCE="5da01499c2492db3322cd15f9e39899c31e86953eaa41f9fed27bf41208e6abe"
spec=importlib.util.spec_from_file_location('installer_original',HERE.parent/'portable_bodies/run.py');lib=importlib.util.module_from_spec(spec);spec.loader.exec_module(lib)
GROUP="Installer targets — "
def names(source):
    text=source.decode().splitlines();ident=[]
    def add(line,prefix):
        m=re.fullmatch(r"\s*it\('([^']*)',.*",text[line-1])
        if not m:raise ValueError("unrecognized pinned declaration at "+str(line))
        ident.append(dict(line=line,title=GROUP+prefix+" "+m[1]))
    for id in ('codex','antigravity'):
        for line in (107,121,129,161,169):add(line,'contract '+id+' location=global')
    for line in (1270,1282,1289):add(line,'registry')
    for line in (203,219,512,524,542,557,573,598,613,635,651,676,684,865,887):add(line,'partial-state idempotency')
    if len(ident)!=28 or len({a['title'] for a in ident})!=28:raise ValueError('bad inventory')
    return ident
def run(up,cli):
    files=lib.pinned_tests(up,lib.PIN,['installer-targets']);src=files['installer-targets'];before=file_sha(cli)
    if sha(src)!=SOURCE:raise ValueError('unexpected upstream bodies')
    rows=names(src);rx='^(?:'+'|'.join(re.escape(r['title']) for r in rows)+')$'
    with tempfile.TemporaryDirectory() as work:
        opts=dict(pattern=rx,expected_count=len(rows),require_assertions=True,alias_names=('../src/installer/targets/registry',),adapter_path=HERE/'adapter.mjs')
        os.environ.pop("CODEWEAVE_BODY_PREPARE",None)
        orig=lib.lane(Path(work),up,cli,False,files,**opts);port=lib.lane(Path(work),up,cli,True,files,**opts)
        os.environ["CODEWEAVE_BODY_PREPARE"]="explicit"
        try: prepared=lib.lane(Path(work)/"two-step",up,cli,True,files,**opts)
        finally: del os.environ["CODEWEAVE_BODY_PREPARE"]
    for r in rows:
        k=('installer-targets.test.ts',r['title']);r['reference'],r['port'],r['explicit_preparation']=orig[k],port[k],prepared[k]
    if before!=file_sha(cli): raise ValueError('candidate changed while measuring')
    return dict(upstream=lib.PIN,source_sha256=SOURCE,runner_sha256=file_sha(Path(__file__)),vitest_lane_sha256=file_sha(HERE.parent/'portable_bodies/run.py'),adapter_sha256=file_sha(HERE/'adapter.mjs'),binary_sha256=before,
        selected=len(rows),original_asserted=sum(r['reference']['status']=='passed' for r in rows),candidate_asserted=sum(r['port']['status']=='passed' for r in rows),
        prepared_sequence_asserted=sum(r['explicit_preparation']['status']=='passed' for r in rows),
        scope='28 unchanged runtime bodies. No-assertions and refused writes remain failures. Registry membership/name and exact ownership differ by design; Pi is not a reference case.',cases=rows)
if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('upstream',type=Path);p.add_argument('binary',type=Path);p.add_argument('out',type=Path);p.add_argument('--strict',action='store_true');a=p.parse_args()
    o=run(a.upstream.resolve(),a.binary.resolve());a.out.write_text(json.dumps(o,indent=2)+'\n');print({k:o[k] for k in ('selected','original_asserted','candidate_asserted','prepared_sequence_asserted')})
    raise SystemExit(int(a.strict and not all(r['reference']['status']==r['port']['status']=='passed' for r in o['cases'])))
