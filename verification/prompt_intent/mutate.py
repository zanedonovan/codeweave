"""Three independently compiled opt-in prompt hint faults; caller-owned temporary target only."""
import argparse,hashlib,io,json,os,subprocess,tarfile,tempfile
from pathlib import Path
EXACT='prompt_evidence::tests::exact_identifier_never_pulls_project_or_source_from_prose'
VOTES='prompt_evidence::tests::repository_vocab_votes_use_real_declared_spans_and_distinct_words'
FAULTS=[
 ('assume-first-repo','prompt_evidence.rs','SELECT min(id) FROM (SELECT id FROM repo LIMIT 2) HAVING count(*)=1','SELECT min(id) FROM (SELECT id FROM repo LIMIT 2)',EXACT),
 ('accept-singleton-segment','lexical_retrieval.rs','if qualified || used.len() >= 2 {','if qualified || !used.is_empty() {',VOTES),
 ('fold-even-explicit-brand','prompt_evidence.rs','&& !shapes.contains(word)','&& true',EXACT)]
def run(root,rev):
    rev=subprocess.check_output(['git','-C',root,'rev-parse',rev+'^{commit}'],text=True).strip()
    src=subprocess.check_output(['git','-C',root,'archive',rev,'Cargo.toml','Cargo.lock','crates'])
    out=[]
    with tempfile.TemporaryDirectory() as w:
        tmp=Path(w);repo=tmp/'repo';repo.mkdir()
        with tarfile.open(fileobj=io.BytesIO(src),mode='r:') as t:t.extractall(repo,filter='data')
        env=dict(os.environ,CARGO_TARGET_DIR=str(tmp/'build'),CARGO_BUILD_JOBS='2',CARGO_PROFILE_DEV_DEBUG='0',CARGO_PROFILE_TEST_DEBUG='0',CARGO_INCREMENTAL='0')
        def test(*args):
            return subprocess.run(['cargo','test','--offline','--locked','-p','cg-core','--lib',*args],cwd=repo,env=env,stdout=subprocess.PIPE,stderr=subprocess.STDOUT,text=True,timeout=420)
        control=test('prompt_')
        if control.returncode or '3 passed' not in control.stdout:raise RuntimeError('unmodified baseline not green: '+control.stdout[-1200:])
        for label,file,old,new,name in FAULTS:
            p=repo/'crates/core/src'/file;good=p.read_text()
            if good.count(old)!=1:raise ValueError('mutation site changed: '+label)
            p.write_text(good.replace(old,new))
            full=name
            result=test(full,'--','--exact')
            if result.returncode==0 and '1 passed' in result.stdout:state='survived'
            elif result.returncode and f'test {full} ... FAILED' in result.stdout and 'panicked at' in result.stdout and '0 passed; 1 failed' in result.stdout:state='killed'
            else:raise RuntimeError('invalid mutation '+label+': '+result.stdout[-1200:])
            p.write_text(good)
            out.append(dict(fault=label,failing_test=full if state=='killed' else None,outcome=state));print(label,state,flush=True)
    return dict(revision=rev,runner_sha256=hashlib.sha256(Path(__file__).read_bytes()).hexdigest(),baseline='3 passed',cases=out)
if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('repository',type=Path);p.add_argument('revision');p.add_argument('out',type=Path)
    a=p.parse_args();d=run(a.repository.resolve(),a.revision);a.out.write_text(json.dumps(d,indent=2)+'\n')
    if not all(c['outcome']=='killed' for c in d['cases']):raise SystemExit(1)
