"""Small placement experiment with one already-linked CLI; never feed these profiles into acceptance."""
import hashlib,json,os,re,subprocess,sys,tempfile
from pathlib import Path
from qa_volumes import snapshot
def digest(p):
    with p.open('rb') as f:return hashlib.file_digest(f,'sha256').hexdigest()
def measure(cli,origin,root,llvm,args,signature):
    with tempfile.TemporaryDirectory(dir=root,prefix='qa-profile-lane-') as tmp:
        tmp=Path(tmp);files=tmp/'profiles';files.mkdir();runs=[]
        for flags,expected in args:
            before=set(files.iterdir())
            run=subprocess.run([cli,*flags],capture_output=True,env={**os.environ,'LLVM_PROFILE_FILE':str(files/'%m-%p.profraw')})
            after=set(files.iterdir());new=after-before
            assert run.returncode==expected and len(new)==1
            added=new.pop();assert re.fullmatch(re.escape(signature)+r'-[0-9]+\.profraw',added.name) and not added.is_symlink() and added.stat().st_size>0
            assert b'LLVM Profile Error' not in run.stderr and b'No space left on device' not in run.stderr
            runs.append(dict(argv=flags,exit=run.returncode,stdout_sha256=hashlib.sha256(run.stdout).hexdigest(),stderr_sha256=hashlib.sha256(run.stderr).hexdigest(),profile_bytes=added.stat().st_size))
        outputs=sorted(files.iterdir());assert len(outputs)==len(runs)
        prof=tmp/'merged';subprocess.run([llvm/'llvm-profdata','merge','-sparse',*outputs,'-o',prof],check=True)
        a=json.loads(subprocess.check_output([llvm/'llvm-cov','export','--skip-functions','--skip-expansions',f'--instr-profile={prof}',cli]))
        physical=[f for unit in a['data']for f in unit['files'] if '/'+origin+'/product/crates/' in f['filename']]
        schema={}
        for f in physical:
            path='crates/'+f['filename'].split('/'+origin+'/product/crates/',1)[1]
            assert path not in schema
            schema[path]={'summary':{k:[v['count'],v['covered']]for k,v in f['summary'].items()},
                          'branch_span_sides':sorted([*b[:4],bool(b[4]),bool(b[5]),*b[6:]]for b in f['branches']),
                          'segments':sorted([*s[:2],bool(s[2]),*s[3:]]for s in f['segments'])}
        assert schema and sum(sum(1 for s in f['segments'] if s[2]) for f in schema.values())>0
        return runs,hashlib.sha256(json.dumps(schema,sort_keys=True,separators=(',',':')).encode()).hexdigest(),len(schema)

if __name__=='__main__':
    cli,snapshot_dir,work,overflow,llvm,out=map(lambda s:Path(s).resolve(),sys.argv[1:])
    m=json.loads((snapshot_dir/'manifest.json').read_bytes());ident=snapshot_dir/'profile-identities.json'
    assert m['binary_sha256']==digest(cli) and m['receipts_sha256'][ident.name]==digest(ident)
    sig=json.loads(ident.read_bytes())['current_compiled_cli_signature'].removesuffix('.profraw')
    assert work.stat().st_dev!=overflow.stat().st_dev
    args=[(['--version'],0),(['--help'],0),(['--no-such-fixture-option'],2)]
    a=measure(cli,snapshot_dir.name,work,llvm,args,sig); b=measure(cli,snapshot_dir.name,overflow,llvm,args,sig)
    assert a==b
    out.write_text(json.dumps({'previous_measured_test_revision':m['product_commit'],'cli_sha256':digest(cli),'llvm_cov_sha256':digest(llvm/'llvm-cov'),'profile_signature':sig,'sampled_files':a[2],'identical_region_segment_and_branch_outcome_digest':a[1],'workload':a[0],'target_filesystems':snapshot({'workspace':work,'independent_scratch':overflow})['targets'],'pilot_source_sha256':digest(Path(__file__)),'scope':'Same immutable linked executable on two isolated profile destinations. One exact CLI producer and fresh profile per process, same argv/exits, normalized covered source segments, branch spans/sides and per-metric denominators. Only these commands, not a full-workspace or performance proof. Pilot profiles discarded before any acceptance work.'},indent=2)+'\n')
