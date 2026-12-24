"""Exact eight already-paired original bodies with their existing adapters, no denominator change."""
import argparse,hashlib,importlib.util,json,re,subprocess,tempfile
from pathlib import Path
HERE=Path(__file__).resolve().parent
V=HERE.parent
LANE=V/'portable_bodies/run.py'
AST=V/'quality/phase16_sites.cjs'
P=importlib.util.spec_from_file_location('watch_repeat_lane',LANE);base=importlib.util.module_from_spec(P);P.loader.exec_module(base)
SITES={'watcher':[487,785,801,817],'sync':[800,816,825,832]}
OLD={'watcher':'p16-watch.json','sync':'scoped-sync.json'}
def run(up,cli,probe,prior):
    binary_hash,probe_hash=base.digest(cli),base.digest(probe)
    old_hashes={p:base.digest(prior/p)for p in OLD.values()}
    for name in ('manifest.json',*OLD.values()):
        sealed=subprocess.check_output(['git','-C',V.parent,'show','a06ccfa:verification/quality/3f9f53f/'+name])
        assert (prior/name).read_bytes()==sealed,'changed sealed prior input'
    manifest=json.loads((prior/'manifest.json').read_text())
    # The frozen independent prior inputs are required verbatim, not owner claims.
    assert manifest['product_commit']=='3f9f53f32fdb5b25459c53a15b358e7c77ae38b3' and manifest['reference']==base.PIN
    assert manifest['binary_sha256']=='842c4881d1fa39f8fdb82c7a1db62a36752fa7541b101bf082b59eb2fbbbb767'
    assert all(manifest['receipts_sha256'][p]==h for p,h in old_hashes.items())
    cases=[];suites={};sources=[Path(__file__),LANE,AST]
    for stem,lines in SITES.items():
        pin=base.pinned_tests(up,base.PIN,(stem,));text=pin[stem]
        suites[stem+'.test.ts']=hashlib.sha256(text).hexdigest()
        select=json.loads(subprocess.check_output(['node',AST,up],input=json.dumps({'file':stem+'.test.ts','source':text.decode(),'lines':lines}).encode()))
        keys={(r['file'],r['title']):r for r in select}
        assert len(keys)==4 and {r['line']for r in select}==set(lines)
        prev=json.loads((prior/OLD[stem]).read_text())
        assert prev['upstream']==base.PIN and prev['binary_sha256']==manifest['binary_sha256']
        previous={(r['file'],r['title']):r for r in prev['cases'] if r['line']in lines}
        assert previous.keys()==keys.keys()
        for key in keys:
            assert previous[key]['reference']['status']==previous[key]['rust']['status']=='passed'
        pattern='^(?:'+'|'.join(re.escape(r['title'])for r in select)+')$'
        opts=dict(pattern=pattern,expected_count=4,require_assertions=True)
        if stem=='watcher':
            w=V/'watch_storage';adapter=V/'watch_batches/adapter.mjs'
            supports={'storage.mjs':w/'adapter.mjs','cli-core.mjs':V/'portable_bodies/adapter.mjs'}
            opts.update(support_modules=supports,allow_watch=True,adapter_path=adapter,alias_names=('../src/index','../src/sync/watcher'))
            sources.extend([adapter,*supports.values(),w/'supervise.py',V.parent/'crates/cli/examples/watch_queue_probe.rs'])
        else:
            adapter=V/'sync_remaining/adapter.mjs'
            opts.update(adapter_path=adapter,alias_names=('../src/project-config','../src/extraction','../src/index'))
            sources.append(adapter)
        with tempfile.TemporaryDirectory(prefix='watch-alias-original27-') as tmp:
            work=Path(tmp);exe=work/'codeweave';exe.symlink_to(cli)
            (work/'storage-probe').symlink_to(probe)
            (work/'supervise.py').write_bytes((V/'watch_storage/supervise.py').read_bytes())
            a=base.lane(work,up,exe,False,pin,**opts);b=base.lane(work,up,exe,True,pin,**opts)
            assert a.keys()==b.keys()==keys.keys() and pin==base.pinned_tests(up,base.PIN,(stem,))
            cases.extend({**r,'reference':a[k],'rust':b[k],'prior_reference':previous[k]['reference'],'prior_rust':previous[k]['rust']}for k,r in keys.items())
    assert len(cases)==8 and sum(c['expect_sites']for c in cases)==23
    for p in set(sources)-{Path(__file__)}:
        # The actual selected native transport itself must still be the sealed .69 source.
        path=str(p.relative_to(V.parent))
        sealed=subprocess.check_output(['git','-C',V.parent,'show','a06ccfa:'+path])
        assert p.read_bytes()==sealed,'changed historical transport '+path
    assert (base.digest(cli),base.digest(probe))==(binary_hash,probe_hash)
    assert all(base.digest(prior/p)==h for p,h in old_hashes.items())
    return {'upstream':base.PIN,'binary_sha256':binary_hash,'probe_sha256':probe_hash,'sources':{str(p.relative_to(V.parent)):base.digest(p) for p in sorted(set(sources))},'suites':suites,'prior_reports_sha256':old_hashes,'new_declaration_sites':0,'cases':cases}
if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__)
    for n in ('upstream','cli','probe','prior','out'):p.add_argument('--'+n,required=True,type=Path)
    a=p.parse_args();d=run(a.upstream.resolve(),a.cli.resolve(),a.probe.resolve(),a.prior.resolve());a.out.write_text(json.dumps(d,indent=2,ensure_ascii=False)+'\n')
    for key in ('reference','rust'):print(key,sum(c[key]['status']=='passed' for c in d['cases']),'/8')
    if any(c['reference']['status']!='passed' or c['rust']['status']!='passed' for c in d['cases']):raise SystemExit(1)
