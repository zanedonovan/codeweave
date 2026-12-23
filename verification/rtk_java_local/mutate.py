"""Named source guards compiled and tested on the exact frozen product.
Uses existing locked test-profile dependencies read-only, bounded temporary output."""
import importlib.util,json,subprocess,sys,tarfile,tempfile
from pathlib import Path
H=Path(__file__).resolve().parent
M=H.parent/'framework_route_bodies/mutate.py'
sp=importlib.util.spec_from_file_location('lane',M);lane=importlib.util.module_from_spec(sp);sp.loader.exec_module(lane)
RTK=(
 ('ignore-closed-api-uses','../frontend_stores/rtk','''spelling != api
                    || strict_api.get(&(api, *declared)) == Some(&n.start_byte())
                    || safe_rhs.contains(&n.start_byte())''','true','exact_export_and_relative_import_are_required_with_lexical_and_mutation_vetoes'),
 ('accept-ambiguous-source-filename','../frontend_stores/rtk','candidates.len() == 1 && candidates.contains(&chosen)','candidates.contains(&chosen)','exact_export_and_relative_import_are_required_with_lexical_and_mutation_vetoes'),
)
JAVA=(('allow-private-method','../java_wiring/local_fields','|| modifiers(m).any(|m| matches!(m.kind(), "private" | "protected"))','|| false','actual_same_unit_explicit_field_site_is_not_name_or_overload_guess'),)
def main(root,target,product,out):
    expected=subprocess.check_output(['git','-C',root,'rev-parse',product],text=True).strip()
    if subprocess.check_output(['git','-C',root,'diff','--name-only',expected,'HEAD','--','crates','Cargo.lock','Cargo.toml']).strip():raise ValueError('runtime source changed since frozen product')
    with tempfile.TemporaryDirectory(prefix='cw-rtk-java-local-mut-')as tmp:
        w=Path(tmp)
        # Exact source archive, not current mutable checkout.
        with subprocess.Popen(['git','-C',root,'archive',expected],stdout=subprocess.PIPE)as proc:
            with tarfile.open(fileobj=proc.stdout,mode='r|*')as tar:
                tar.extractall(w,filter='data')
            if proc.wait()!=0:raise ValueError('git archive failed')
        rtk=lane.execute(w,target,'rtk_hook_consumers',RTK,2)
        java=lane.execute(w,target,'java_local_field',JAVA,2)
    assert all(x['state']=='killed'for r in (rtk,java)for x in r['mutations'])
    out.write_text(json.dumps({'product_commit':expected,'runner_sha256':lane.digest(Path(__file__)),'lane_sha256':lane.digest(M),'rtk':rtk,'java':java},indent=2)+'\n')
if __name__=='__main__':
    root,target,product,out=sys.argv[1:]
    main(Path(root).resolve(),Path(target).resolve(),product,Path(out).resolve())
