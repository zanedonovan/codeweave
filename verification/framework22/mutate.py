"""Small selected compiling faults; shared artifacts are inputs only."""
from pathlib import Path
import importlib.util,json,sys,subprocess
H=Path(__file__).resolve().parent
sp=importlib.util.spec_from_file_location('mutation',H.parent/'framework_route_bodies/mutate.py');m=importlib.util.module_from_spec(sp);sp.loader.exec_module(m)
cases=[
 ('react_routes',9,[('accept-lookalike-kit','kit','[v]if v=="2.20.8"','[v]if v.contains("2.20.8")','sveltekit_data_stays_with_its_own_declared_server_export_and_retracts')]),
 ('rn_events',7,[('accept-overloaded-helper','../native_mobile/events/forwarder','let [m] = methods.as_slice()','let Some(m) = methods.last()','one_hop_private_event_uses_the_registered_receiver_and_true_argument_flow')]),
 ('native_mobile',8,[('restore-unbounded-ids','identity','sum::<usize>() <= 384','sum::<usize>() <= 65536','overlong_registered_method_ids_remain_bounded_scoped_and_targetable')])]
if __name__=='__main__':
    root,target,out=map(lambda x:Path(x).resolve(),sys.argv[1:]);results={}
    for suite,count,faults in cases:
        try:results[suite]=m.execute(root,target,suite,faults,count)
        except subprocess.CalledProcessError as e:raise SystemExit(e.stderr.decode(errors='replace')[-2400:])
        out.write_text(json.dumps({'driver_sha256':m.digest(Path(__file__)),'suites':results},indent=2)+'\n')
    out.write_text(json.dumps({'driver_sha256':m.digest(Path(__file__)),'suites':results},indent=2)+'\n')
    assert all(f['state']=='killed'for v in results.values() for f in v['mutations'])
