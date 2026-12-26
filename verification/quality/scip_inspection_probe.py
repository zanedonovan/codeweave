"""Same candidate scip-inspection SDK example; independent optional QA subject, never a release member."""
import os,json,subprocess
from pathlib import Path
import library_probe as L
import whole_body as Q
import scip_inspection_profiles as S
SCOPE='candidate-scip-inspection-probe'
EXAMPLE='scip_inspect'
PROBE='scip-inspection-probe'; LOG='scip-inspection-probe-cargo.jsonl'; RECEIPT='scip-inspection-probe.json'; ERROR='scip-inspection-probe-error.json'
SOURCE='crates/indexer/examples/scip_inspect.rs'
PATHS=('Cargo.toml','Cargo.lock','crates','crates/indexer')
RUSTC='scip-inspection-probe-rustc.txt'; RC='scip-inspection-probe-build-rc.txt'
def compiler_identity():
    return subprocess.check_output(['rustc','-vV'],text=True).strip()
def paths():
    root=Path(os.environ['RUNNER_TEMP']).resolve(strict=True)
    return root/'body-build/release/examples'/EXAMPLE,root/'scip-inspection-cargo.jsonl'
def source_objects(commit):
    Q.clean_revision(Q.ROOT,commit)
    Q.need(not Q.git(Q.ROOT,'ls-files','--others','--exclude-standard','--',*PATHS,'.cargo'),'untracked scip-inspection build sources')
    Q.need(not Q.git(Q.ROOT,'ls-files','--','.cargo'),'unreviewed cargo config source')
    Q.need(Q.digest(Q.ROOT/SOURCE)==S.PROBE_SOURCE_SHA256,'unreviewed SCIP SDK source')
    return {p:Q.git(Q.ROOT,'rev-parse',commit+':'+p).decode() for p in PATHS}
def cargo_record(raw,root,probe):
    root,probe=map(L.canonical_absolute,(root,probe))
    Q.need(probe.parts[-4:]==('body-build','release','examples',EXAMPLE),'wrong scip-inspection executable target')
    rows=[L.unique_json(line) for line in raw.splitlines() if line.strip()]
    Q.need(rows and rows[-1]=={'reason':'build-finished','success':True},'scip-inspection Cargo build not successful')
    matches=[r for r in rows if r.get('reason')=='compiler-artifact' and r.get('target',{}).get('name')==EXAMPLE]
    Q.need(len(matches)==1,'missing or repeated scip-inspection compiler artifact')
    r=matches[0]
    Q.need(r['target']['kind']==['example'] and r['target']['crate_types']==['bin'] and str(r['profile']['opt_level'])=='3' and r['profile']['test'] is False and L.canonical_absolute(r['target']['src_path'])==root/SOURCE and L.canonical_absolute(r['executable'])==probe and r['package_id']=='path+'+(root/'crates/indexer').as_uri()+'#cg-indexer@0.1.0' and r['features']==[] and L.canonical_absolute(r['manifest_path'])==root/'crates/indexer/Cargo.toml','wrong scip-inspection compiler output')
    return {'package_id':r['package_id'],'features':r['features']}
def capture(probe,log,base):
    probe,log=map(Path,(probe,log))
    Q.need((probe,log)==paths(),'unexpected actual scip-inspection producer paths')
    compiler=L.read_bytes(log.parent/'scip-inspection-rustc.txt',L.META_LIMIT)
    rc=L.read_bytes(log.parent/'scip-inspection-build-rc',128)
    Q.need(rc==b'0\n','actual scip-inspection build exit is not zero')
    Q.need(compiler.decode().strip()==base['rustc']==compiler_identity(),'scip-inspection compiler identity changed')
    stamp=L.current_stamp(base['candidate_commit'])
    Q.need(base['cli_sha256']==base['release_member']['member_sha256'],'wrong base archive provenance')
    tree=source_objects(stamp['commit'])
    raw=L.read_bytes(log,L.LOG_LIMIT)
    cargo=cargo_record(raw,str(Q.ROOT),str(probe))
    digest=L.producer_digest(probe,example=EXAMPLE)
    Q.need(digest not in (base['cli_sha256'],base['probe_sha256']),'scip-inspection subject substituted for archive/extraction')
    for name in ('inspect_routes','core_query_probe','graph_query_probe','inspect_imports'):
        try: other_digest=L.producer_digest(probe.with_name(name),example=name)
        except (ValueError,TypeError,OSError): continue
        Q.need(digest!=other_digest,'scip-inspection subject substituted for '+name)
    return dict(scope=SCOPE,stamp=stamp,probe_sha256=digest,cargo_artifacts_sha256=Q.sha(raw),candidate_source_objects=tree,archive_member=base['release_member'],extraction_probe_sha256=base['probe_sha256'],producer_root=str(Q.ROOT),producer_probe=str(probe),probe_source_sha256=Q.digest(Q.ROOT/SOURCE),cargo_lock_sha256=Q.digest(Q.ROOT/'Cargo.lock'),cargo=cargo,rustc=base['rustc'],rustc_receipt_sha256=Q.sha(compiler),build_rc_sha256=Q.sha(rc))
def stage(out,base,probe,log,first):
    out=Path(out)
    raw=L.read_bytes(out/'provenance.json',L.META_LIMIT)
    Q.need(L.unique_json(raw)==base,'base provenance changed before scip-inspection staging')
    Q.need(capture(probe,log,base)==first,'scip-inspection subject or source changed while measuring')
    L.copy_producer_probe(probe,out/PROBE,first['probe_sha256'],example=EXAMPLE)
    L.copy_held(log,out/LOG,L.LOG_LIMIT,first['cargo_artifacts_sha256'])
    L.copy_held(log.parent/'scip-inspection-rustc.txt',out/RUSTC,L.META_LIMIT,first['rustc_receipt_sha256'])
    L.copy_held(log.parent/'scip-inspection-build-rc',out/RC,128,first['build_rc_sha256'])
    Q.need(capture(probe,log,base)==first and L.read_bytes(out/'provenance.json',L.META_LIMIT)==raw,'scip-inspection subject changed while staging')
    with (out/RECEIPT).open('x') as stream:json.dump(dict(first,provenance_sha256=Q.sha(raw)),stream,sort_keys=True);stream.write('\n')
def bind(subset,member,stamp):
    subset=Path(subset).absolute();Q.need(subset.resolve(strict=True)==subset,'noncanonical scip-inspection evidence directory')
    bad=subset/ERROR;Q.need(not bad.exists() and not bad.is_symlink(),'producer reported scip-inspection probe staging error')
    Q.need(L.unique_json(L.read_bytes(subset/'candidate-run.json',L.META_LIMIT))==stamp and stamp==L.current_stamp(stamp['commit']),'wrong scip-inspection attempt')
    raw=L.read_bytes(subset/'provenance.json',L.META_LIMIT);base=L.unique_json(raw)
    receipt=L.unique_json(L.read_bytes(subset/RECEIPT,L.META_LIMIT))
    Q.need(base['candidate_commit']==stamp['commit'] and base['release_member']==member and base['cli_sha256']==member['member_sha256'],'wrong scip-inspection base archive')
    log=L.read_bytes(subset/LOG,L.LOG_LIMIT)
    compiler=L.read_bytes(subset/RUSTC,L.META_LIMIT)
    rc=L.read_bytes(subset/RC,128)
    Q.need(rc==b'0\n','transferred scip-inspection build exit is not zero')
    Q.need(compiler.decode().strip()==base['rustc'],'scip-inspection compiler receipt mismatch')
    cargo=cargo_record(log,receipt['producer_root'],receipt['producer_probe'])
    exe=subset/PROBE;digest=L.held_digest(exe,L.PROBE_LIMIT)
    Q.need(digest not in (base['cli_sha256'],base['probe_sha256']),'scip-inspection subject substituted for archive/extraction')
    expected=dict(scope=SCOPE,stamp=stamp,probe_sha256=digest,cargo_artifacts_sha256=Q.sha(log),candidate_source_objects=source_objects(stamp['commit']),archive_member=member,extraction_probe_sha256=base['probe_sha256'],producer_root=receipt['producer_root'],producer_probe=receipt['producer_probe'],probe_source_sha256=Q.digest(Q.ROOT/SOURCE),cargo_lock_sha256=Q.digest(Q.ROOT/'Cargo.lock'),cargo=cargo,rustc=base['rustc'],rustc_receipt_sha256=Q.sha(compiler),build_rc_sha256=Q.sha(rc),provenance_sha256=Q.sha(raw))
    Q.need(receipt==expected,'wrong scip-inspection source/receipt/archive binding')
    # Other optional role failures are independent. If their held bytes are available,
    # scip-inspection cannot relabel either executable as its own subject.
    for name in ('route-probe','core-query-probe','graph-navigation-probe','import-catalog-probe'):
        try: other_digest=L.held_digest(subset/name,L.PROBE_LIMIT)
        except (ValueError,TypeError,OSError): continue
        Q.need(digest!=other_digest,'scip-inspection subject substituted for '+name)
    return exe,receipt
