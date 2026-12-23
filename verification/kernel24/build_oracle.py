#!/usr/bin/env python3
"""Build a quarantined diagnostic addon; never place it in upstream or in the port."""
import argparse,difflib,hashlib,json,os,re,shutil,subprocess,tempfile,tomllib
from pathlib import Path
PIN='0be8aa41994daa80a3f2262bed4c6ff12dc4494b'
def git(up,*args):return subprocess.check_output(['git','-C',up,*args])
def sha(b):return hashlib.sha256(b).hexdigest()
def run(up,out,cargo):
    assert git(up,'rev-parse','HEAD').decode().strip()==PIN
    assert git(up,'diff',PIN,'--','codegraph-kernel')==b'' and git(up,'ls-files','--others','--exclude-standard','--','codegraph-kernel')==b''
    out.mkdir(parents=True,exist_ok=True)
    spec=up/'codegraph-kernel/Cargo.lock';locked=tomllib.loads(spec.read_text())['package']
    archives={}
    for dep in locked:
        if 'source' not in dep:continue
        assert dep['source']=='registry+https://github.com/rust-lang/crates.io-index'
        token=dep['name']+'-'+dep['version']+'.crate'
        candidates=list((cargo/'registry/cache').glob('*/'+token))
        assert candidates and any(sha(p.read_bytes())==dep['checksum'] for p in candidates),f'missing/unverified locked archive: {token}'
        archives[token]=dep['checksum']
    assert len(archives)==73
    with tempfile.TemporaryDirectory() as work:
        work=Path(work);pristine=work/'pristine';patched=work/'patched';target=work/'target'
        # The checkout's complete crate subtree is verified by Git above.
        shutil.copytree(up/'codegraph-kernel',pristine,ignore=shutil.ignore_patterns('target','prebuilds'))
        env=dict(os.environ,CARGO_TARGET_DIR=str(target),CARGO_INCREMENTAL='0',CARGO_PROFILE_DEV_DEBUG='0',CARGO_BUILD_JOBS='2',CFLAGS='-g0',CXXFLAGS='-g0')
        def build(folder):
            return subprocess.run(['cargo','build','--offline','--locked','--manifest-path',folder/'Cargo.toml'],env=env,capture_output=True,timeout=420)
        first=build(pristine);log=first.stderr.decode();assert first.returncode!=0 and not (target/'debug/libcodegraph_kernel.so').exists(),'unexpected original result, stop for review'
        pattern=r'error\[E0433\]: cannot find module or crate `env` in this scope\n\s*--> (src/[^:]+):(\d+):\d+'
        errors=re.findall(pattern,log);assert len(errors)==14 and len(re.findall(r'^error\[',log,re.M))==14
        problems=[dict(source=s,line=int(n),rustc='E0433',unresolved='env')for s,n in errors]
        # All original diagnostics reproduced; add only these missing std:: qualifiers.
        shutil.copytree(pristine,patched);parts=[]
        for file in sorted({s for s,_ in errors}):
            f=patched/file;s=f.read_text();lines=s.splitlines(True)
            for x,n in errors:
                if x!=file:continue
                i=int(n)-1;assert lines[i].count('or_else(|_| env::var(')==1
                lines[i]=lines[i].replace('or_else(|_| env::var(','or_else(|_| std::env::var(')
            f.write_text(''.join(lines));parts.extend(difflib.unified_diff(s.splitlines(True),lines,fromfile='a/'+file,tofile='b/'+file,n=1))
        diff=''.join(parts);(out/'import-only.patch').write_text(diff)
        second=build(patched);assert second.returncode==0,second.stderr.decode()[-1500:]
        so=out/'patched-diagnostic.node';shutil.copyfile(target/'debug/libcodegraph_kernel.so',so)
        info=json.loads(subprocess.check_output(['node','-e','console.log(JSON.stringify(require(process.argv[1]).contractInfo()))',so]))
        assert info['abiVersion']==2 and {'typescript','c','cpp','ruby'}<=set(info['languages'])
        compile_log=log.replace(str(work),'$WORK').replace(str(cargo),'$CARGO_HOME');(out/'original-compiler.txt').write_text(compile_log)
        issue=dict(diagnostics=problems,patch_sha256=sha(diff.encode()),registry_count=73,lock_sha256=sha(spec.read_bytes()))
        (out/'build-issues.json').write_text(json.dumps(issue,indent=2)+'\n')
        receipt=dict(**issue,original_compile_success=False,patched_addon_sha256=sha(so.read_bytes()),upstream_commit=PIN,upstream_crate_tree=git(up,'rev-parse','HEAD:codegraph-kernel').decode().strip(),contract=info,rustc=subprocess.check_output(['rustc','--version'],text=True).strip(),node=subprocess.check_output(['node','--version'],text=True).strip(),platform=subprocess.check_output(['rustc','-vV'],text=True).split('host: ')[1].splitlines()[0],compiler_diagnostics_sha256=sha(compile_log.encode()),registry_sha256=archives)
        (out/'attestation.json').write_text(json.dumps(receipt,indent=2)+'\n')
        print('unaltered build rejected; 14 missing imports; quarantined correction loads ABI',info['abiVersion'])
if __name__=='__main__':
    a=argparse.ArgumentParser();a.add_argument('upstream',type=Path);a.add_argument('out',type=Path);a.add_argument('--cargo-home',type=Path,default=Path(os.environ.get('CARGO_HOME','~/.cargo')).expanduser());p=a.parse_args();run(p.upstream.resolve(),p.out.resolve(),p.cargo_home.resolve())
