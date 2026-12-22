#!/usr/bin/env python3
"""Real Rust LLVM statement/branch coverage for Pinia production logic; exact isolated package."""
import argparse,hashlib,json,os,shutil,subprocess,tempfile
from pathlib import Path
def main():
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('--root',required=True,type=Path);p.add_argument('--target',required=True,type=Path);p.add_argument('--output',required=True,type=Path);a=p.parse_args();root=a.root.resolve()
    with tempfile.TemporaryDirectory(prefix='pinia-coverage-') as tmp:
        w=Path(tmp);d=w/'crates';d.mkdir();shutil.copytree(root/'crates/indexer',d/'indexer')
        package='cg-indexer-pinia-coverage';m=d/'indexer/Cargo.toml'
        m.write_text(m.read_text().replace('name = "cg-indexer"',f'name = "{package}"')+'\n[lib]\nname="cg_indexer"\n')
        for n in ('core','extract','kernel'):(d/n).symlink_to(root/'crates'/n,target_is_directory=True)
        (w/'Cargo.toml').write_text('[workspace]\nmembers=["crates/*"]\nresolver="2"\n')
        shutil.copy2(root/'Cargo.lock',w/'Cargo.lock')
        (w/'verification').symlink_to(root/'verification',target_is_directory=True)
        for f in (d/'indexer/src/lib.rs',d/'indexer/src/pinia.rs',d/'indexer/tests/pinia_links.rs'):
            with f.open('a') as h:h.write(f'\n// Coverage run {w.name}\n')
        wrapper=w/'compiler';wrapper.write_text("""#!/bin/sh
compiler=$1; shift
case " $* " in
 *" --crate-name cg_indexer "*|*" --crate-name pinia_links "*) exec "$compiler" "$@" -C instrument-coverage -C link-dead-code -Z coverage-options=branch ;;
 *) exec "$compiler" "$@" ;;
esac
""");wrapper.chmod(0o700)
        env=dict(os.environ,CARGO_TARGET_DIR=str(a.target.resolve()),RUSTC_WRAPPER=str(wrapper),RUSTC_BOOTSTRAP='1',LLVM_PROFILE_FILE=str(w/'%m-%p.profraw'))
        args=['cargo','test','--offline','-p',package,'--test','pinia_links','--no-run','--message-format=json']
        subprocess.run(args,cwd=w,env=env,stdout=subprocess.DEVNULL,check=True)
        built=subprocess.run([*args,'--locked'],cwd=w,env=env,stdout=subprocess.PIPE,text=True,check=True)
        binaries=[o['executable'] for r in built.stdout.splitlines() if (o:=json.loads(r)).get('executable') and o.get('profile',{}).get('test')]
        assert len(binaries)==1,binaries
        subprocess.run(binaries,cwd=w,env=env,check=True,stdout=subprocess.DEVNULL)
        sysroot=Path(subprocess.check_output(['rustc','--print','sysroot'],text=True).strip())
        host=next(line.split(': ',1)[1] for line in subprocess.check_output(['rustc','-vV'],text=True).splitlines() if line.startswith('host:'));llvm=sysroot/'lib/rustlib'/host/'bin'
        subprocess.run([llvm/'llvm-profdata','merge','-sparse','-o',w/'merged',*w.glob('*.profraw')],check=True)
        report=json.loads(subprocess.check_output([llvm/'llvm-cov','export','--summary-only','--instr-profile='+str(w/'merged'),binaries[0]]))
        file=next(f for f in report['data'][0]['files'] if Path(f['filename']).resolve()==(d/'indexer/src/pinia.rs').resolve())
        sources={str(path.relative_to(root)):hashlib.sha256(path.read_bytes()).hexdigest() for path in (root/'crates/indexer/src/pinia.rs',root/'crates/indexer/tests/pinia_links.rs',root/'crates/indexer/tests/fixtures/frontend_stores/pinia-store.json')}
        a.output.write_text(json.dumps({'inputSha256':sources,'scope':'only crates/indexer/src/pinia.rs, using the public pinia_links integration tests, including a labelled synthetic compiler-document precedence control; not whole project, no excluded code from this source','rustc':subprocess.check_output(['rustc','--version'],text=True).strip(),'counts':{k:file['summary'][k] for k in ('lines','functions','branches','regions')}},indent=2)+'\n')
if __name__=='__main__':main()
