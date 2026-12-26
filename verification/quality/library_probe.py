"""Transfer an actual same-candidate library example, never a release member."""
import hashlib,json,os,stat,sys
from contextlib import contextmanager
from pathlib import Path
import whole_body as Q
# Shared held regular-file custody, no generic archive extraction here.
sys.path.insert(0,str(Q.ROOT/'packaging'))
try:
    import linux_qa_attempt as custody
finally:
    sys.path.pop(0)
Q.need(Path(custody.__file__).resolve()==Q.ROOT/'packaging/linux_qa_attempt.py','wrong probe custody module')
SCOPE='candidate-library-probe'
PROBE='library-probe'; LOG='library-probe-cargo.jsonl'; RECEIPT='library-probe.json'
PROBE_LIMIT=128*1024*1024; LOG_LIMIT=16*1024*1024; META_LIMIT=1024*1024
PATHS=('Cargo.toml','Cargo.lock','crates/extract','crates/kernel','crates/core')
def unique_json(raw):
    def unique(pairs):
        obj={}
        for k,v in pairs:
            Q.need(k not in obj,'duplicate probe evidence field: '+k);obj[k]=v
        return obj
    return json.loads(raw,object_pairs_hook=unique)
def read_bytes(path,limit):
    with custody.held_regular(path,limit) as stream:return b''.join(custody.chunks(stream))
def held_digest(path,limit):
    h=hashlib.sha256()
    with custody.held_regular(path,limit) as stream:
        for chunk in custody.chunks(stream):h.update(chunk)
    return h.hexdigest()
def held_output_log(path, limit, expected_size, *, retain=False):
    """Held child output stream, not an archive, JSON input or probe."""
    h=hashlib.sha256();body=bytearray() if retain else None
    with custody.held_regular(path,limit,allow_empty=True) as stream:
        Q.need(os.fstat(stream.fileno()).st_size==expected_size,'diagnostic output size changed')
        for chunk in custody.chunks(stream):
            h.update(chunk)
            if body is not None:body.extend(chunk)
    return h.hexdigest(),bytes(body) if body is not None else None
def copy_held(source,target,limit,expected):
    h=hashlib.sha256()
    with custody.held_regular(source,limit) as stream, target.open('xb') as out:
        for chunk in custody.chunks(stream):h.update(chunk);out.write(chunk)
    Q.need(h.hexdigest()==expected==held_digest(target,limit),'probe transfer hash mismatch')
def canonical_absolute(value):
    p=Path(value);Q.need(p.is_absolute() and '..' not in p.parts and str(p)==value,'noncanonical producer path');return p
def producer_paths(probe,log):
    root=Path(os.environ['RUNNER_TEMP']).resolve(strict=True)
    Q.need(probe==root/'body-build/release/examples/portable_body_probe' and log==root/'body-cargo.jsonl','unexpected actual Cargo staging path')
@contextmanager
def held_producer_probe(path, *, example="portable_body_probe"):
    # Cargo may link its own example outputs; only this exact verified producer path is allowed.
    root=Path(os.environ['RUNNER_TEMP']).resolve(strict=True)
    Q.need(example in ('portable_body_probe','inspect_routes','core_query_probe','graph_query_probe','inspect_imports','scip_inspect'),'unknown producer example')
    Q.need(path==root/'body-build/release/examples'/example,'not the confined producer example')
    def named():
        st=path.lstat();Q.need(path.resolve(strict=True)==path and stat.S_ISREG(st.st_mode) and st.st_nlink>=1 and 0<st.st_size<=PROBE_LIMIT,'unsafe producer example');return custody.archive_stat(st)
    before=named()
    with os.fdopen(os.open(path,os.O_RDONLY|os.O_NOFOLLOW|os.O_NONBLOCK),'rb') as stream:
        Q.need(custody.archive_stat(os.fstat(stream.fileno()))==before,'producer example changed before open')
        yield stream
        Q.need(custody.archive_stat(os.fstat(stream.fileno()))==before==named(),'producer example changed during read')
def producer_digest(path, *, example="portable_body_probe"):
    h=hashlib.sha256()
    with held_producer_probe(path,example=example) as stream:
        for chunk in custody.chunks(stream):h.update(chunk)
    return h.hexdigest()
def copy_producer_probe(source,target,expected, *, example="portable_body_probe"):
    h=hashlib.sha256()
    with held_producer_probe(source,example=example) as stream,target.open('xb') as out:
        for chunk in custody.chunks(stream):h.update(chunk);out.write(chunk)
    Q.need(h.hexdigest()==expected==held_digest(target,PROBE_LIMIT),'producer example transfer mismatch')
def check_cargo(raw,prov,root,probe):
    root,probe=map(canonical_absolute,(root,probe))
    Q.need(probe.parts[-3:]==('release','examples','portable_body_probe'),'wrong producer example path')
    Q.need(Q.sha(raw)==prov['cargo_artifacts_sha256'],'wrong Cargo log bytes')
    rows=[unique_json(line) for line in raw.splitlines() if line.strip()]
    Q.need(rows and rows[-1]=={'reason':'build-finished','success':True},'missing actual successful build end')
    matches=[r for r in rows if r.get('reason')=='compiler-artifact' and r.get('target',{}).get('name')=='portable_body_probe']
    Q.need(len(matches)==1,'missing or repeated probe compiler artifact')
    r=matches[0];Q.need(r['target']['kind']==['example'] and str(r['profile']['opt_level'])=='3' and canonical_absolute(r['target']['src_path'])==root/'crates/extract/examples/portable_body_probe.rs' and canonical_absolute(r['executable'])==probe and r['package_id']==prov['probe_package_id'] and r['features']==prov['probe_features'],'wrong candidate library compilation record')
def current_stamp(commit):
    stamp={'repository':os.environ['GITHUB_REPOSITORY'],'commit':os.environ['GITHUB_SHA'],'upstream':Q.PIN,'run_id':os.environ['GITHUB_RUN_ID'],'run_attempt':os.environ['GITHUB_RUN_ATTEMPT']}
    Q.need(stamp['repository']=='zanedonovan/codeweave' and stamp['commit']==commit and all(x.isascii() and x.isdigit() and x[0]!='0' for x in (stamp['run_id'],stamp['run_attempt'])),'wrong producer attempt')
    return stamp
def expected(prov,stamp,member,provhash,producer_root,producer_probe):
    Q.need(prov['candidate_commit']==stamp['commit'] and prov['release_member']==member and prov['cli_sha256']==member['member_sha256'] and prov['probe_sha256']!=prov['cli_sha256'],'probe is not a distinct same-candidate compilation')
    return dict(scope=SCOPE,stamp=stamp,probe_sha256=prov['probe_sha256'],cargo_artifacts_sha256=prov['cargo_artifacts_sha256'],provenance_sha256=provhash,candidate_source_objects=prov['candidate_source_objects'],archive_member=member,producer_root=producer_root,producer_probe=producer_probe)
def stage(out,prov,probe,cargo_log):
    out,probe,cargo_log=map(Path,(out,probe,cargo_log));producer_paths(probe,cargo_log)
    raw=read_bytes(out/'provenance.json',META_LIMIT);Q.need(unique_json(raw)==prov,'producer provenance changed')
    stamp=current_stamp(prov['candidate_commit']);receipt=expected(prov,stamp,prov['release_member'],Q.sha(raw),str(Q.ROOT),str(probe))
    check_cargo(read_bytes(cargo_log,LOG_LIMIT),prov,receipt['producer_root'],receipt['producer_probe'])
    copy_producer_probe(probe,out/PROBE,receipt['probe_sha256']);copy_held(cargo_log,out/LOG,LOG_LIMIT,receipt['cargo_artifacts_sha256'])
    Q.need(producer_digest(probe)==receipt['probe_sha256'] and held_digest(cargo_log,LOG_LIMIT)==receipt['cargo_artifacts_sha256'] and read_bytes(out/'provenance.json',META_LIMIT)==raw,'producer changed while staging')
    with (out/RECEIPT).open('x') as stream:json.dump(receipt,stream,sort_keys=True);stream.write('\n')
def bind(subset,member,stamp):
    subset=Path(subset).absolute();Q.need(subset.resolve(strict=True)==subset,'noncanonical evidence directory')
    rejected=subset/'library-probe-error.json';Q.need(not rejected.exists() and not rejected.is_symlink(),'producer reported a probe staging error')
    Q.need(unique_json(read_bytes(subset/'candidate-run.json',META_LIMIT))==stamp and stamp==current_stamp(stamp['commit']),'wrong probe workflow attempt')
    raw=read_bytes(subset/'provenance.json',META_LIMIT);prov=unique_json(raw);receipt=unique_json(read_bytes(subset/RECEIPT,META_LIMIT))
    Q.need(receipt==expected(prov,stamp,member,Q.sha(raw),receipt['producer_root'],receipt['producer_probe']),'wrong probe receipt or archive binding')
    Q.clean_revision(Q.ROOT,stamp['commit']);Q.need(prov['candidate_source_objects']=={p:Q.git(Q.ROOT,'rev-parse',stamp['commit']+':'+p).decode() for p in PATHS} and prov['cargo_lock_sha256']==Q.digest(Q.ROOT/'Cargo.lock') and prov['probe_source_sha256']==Q.digest(Q.ROOT/'crates/extract/examples/portable_body_probe.rs'),'wrong probe source inputs')
    check_cargo(read_bytes(subset/LOG,LOG_LIMIT),prov,receipt['producer_root'],receipt['producer_probe'])
    probe=subset/PROBE;Q.need(held_digest(probe,PROBE_LIMIT)==receipt['probe_sha256'],'wrong transferred probe bytes')
    return probe,receipt
