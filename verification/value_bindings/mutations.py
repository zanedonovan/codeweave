#!/usr/bin/env python3
"""Replay three real product faults against their independently asserted integration tests."""
import argparse,importlib.util,json,os,shutil,subprocess,tempfile
from pathlib import Path
H=Path(__file__).resolve().parent;R=H.parents[1];helper=H.parent/'native_dispatch_bodies'/'mutate.py'
spec=importlib.util.spec_from_file_location('isolated_compiler',helper);m=importlib.util.module_from_spec(spec);spec.loader.exec_module(m);m.SUITE='semantic_parity'
MUT=[
 ('drop shadow veto','resolution/callbacks.rs','if blocked || r.scip_symbol.is_some()', 'if r.scip_symbol.is_some()', 'callback_value_rebinding_keeps_raw_evidence_and_respects_scope'),
 ('ignore target compiler coverage','resolution/callbacks.rs','(id != r.from_node_id && !self.covered.contains(n.file_path.as_str()))','(id != r.from_node_id)','callback_value_refuses_scip_at_either_endpoint_and_keeps_raw_for_recovery'),
 ('trust Pascal with receiver','resolution/pascal_constants.rs','"defProc" | "declProc" | "with"','"defProc" | "declProc"','pascal_constant_reads_are_scoped_ascii_case_insensitive_and_not_member_or_with_reads')]
def run():
 rows=[]
 with tempfile.TemporaryDirectory() as w:
    w=Path(w);lib,test=m.capture(w,'lib'),m.capture(w,'test');src=w/'src';shutil.copytree(R/'crates/indexer/src',src)
    for mut in [None,*MUT]:
        out=w/'out';out.mkdir()
        if mut:
            name,path,old,new,case=mut;f=src/path;old_src=f.read_text();assert old_src.count(old)==1,name;f.write_text(old_src.replace(old,new))
        else:name='unchanged compiled production compiler';case='';f=src/'lib.rs'
        m.spawn_frozen(lib,out,source=src/'lib.rs');rlib,=out.glob('libcg_indexer-*.rlib');m.spawn_frozen(test,out,library=rlib)
        exe,=[x for x in out.glob(m.SUITE+'-*') if x.is_file() and os.access(x,os.X_OK)]
        p=subprocess.run([exe,case,'--test-threads=1'],cwd=R,capture_output=True,timeout=30);log=(p.stdout+p.stderr).decode()
        if mut: assert p.returncode!=0 and case+' ... FAILED' in log,(name,log[-600:])
        else: assert p.returncode==0 and '7 passed;' in log,log[-900:]
        rows.append(dict(name=name,test=case or m.SUITE,source_sha256=m.digest(f),binary_sha256=m.digest(exe),result='killed_expected_assertion' if mut else 'passed'))
        if mut:f.write_text(old_src)
        shutil.rmtree(out)
 return dict(scope='Three independently compiled mutants of production Rust; normal dependency cache only sees unchanged source. This is not a full-project mutation score.',runner_sha256=m.digest(Path(__file__)),compiler_helper_sha256=m.digest(helper),results=rows)
if __name__=='__main__':
 p=argparse.ArgumentParser(description=__doc__);p.add_argument('out',type=Path);a=p.parse_args();d=run();a.out.write_text(json.dumps(d,indent=2)+'\n');print('3/3 expected assertions killed')
