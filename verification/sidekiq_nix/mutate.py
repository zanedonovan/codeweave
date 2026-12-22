#!/usr/bin/env python3
"""Run successful + mutation controls against isolated copies. Build errors never count as kills."""
import argparse, json, os, shutil, subprocess, tempfile
from pathlib import Path
MUTANTS=[
    ('ruby-mixin-required','sidekiq','if !children(body).any(|c| include(c, src))','if children(body).any(|c| include(c, src))'),
    ('ruby-instance-not-singleton','sidekiq','c.kind() == "method" && method_name','matches!(c.kind(),"method"|"singleton_method") && method_name'),
    ('ruby-first-enqueue-site','sidekiq','sites.sort_by_key(|s| (&s.0, s.4));','sites.sort_by_key(|s| (&s.0, std::cmp::Reverse(s.4)));'),
    ('nix-longest-prefix','nix_options','(2..=path.len().min(6)).rev()','2..=path.len().min(6)'),
    ('nix-no-fallback-on-ambiguous','nix_options','if let [def] = candidates.as_slice()', 'if candidates.len()!=1 {continue;} if let [def] = candidates.as_slice()'),
    ('nix-opaque-quoted-atom','nix_options','a.kind() == "string_expression"','a.kind() == "not_a_string"'),
]
def main(faults=MUTANTS,suite='sidekiq_nix',package='cg-indexer-domain-mutation',scope='six precisely targeted source-level mutations, not exhaustive',lib_tests=False):
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('--root',type=Path,required=True);p.add_argument('--target',type=Path,required=True);p.add_argument('--output',type=Path,required=True);a=p.parse_args()
    root=a.root.resolve();env=dict(os.environ,CARGO_TARGET_DIR=str(a.target.resolve()));cmd=['cargo','test','--offline','--locked','-p',package]+(['--lib'] if lib_tests else ['--test',suite])
    with tempfile.TemporaryDirectory() as work:
        w=Path(work);d=w/'crates';d.mkdir()
        shutil.copytree(root/'crates/indexer',d/'indexer')
        # A distinct package identity isolates subject binaries even when rustc's
        # dependency cache is shared with concurrent baseline checks.
        manifest=d/'indexer/Cargo.toml'
        manifest.write_text(manifest.read_text().replace('name = "cg-indexer"',f'name = "{package}"')+'\n[lib]\nname="cg_indexer"\n')
        for n in ('core','extract','kernel'):(d/n).symlink_to(root/'crates'/n,target_is_directory=True)
        (w/'Cargo.toml').write_text('[workspace]\nmembers=["crates/*"]\nresolver="2"\n')
        shutil.copy2(root/'Cargo.lock',w/'Cargo.lock')
        subprocess.run([x for x in cmd if x!='--locked']+['--no-run'],cwd=w,env=env,check=True,stdout=subprocess.DEVNULL,stderr=subprocess.PIPE)
        (w/'verification').symlink_to(root/'verification',target_is_directory=True)
        def run():
            r=subprocess.run(cmd,cwd=w,env=env,stdout=subprocess.PIPE,stderr=subprocess.STDOUT,text=True,timeout=600)
            if r.returncode==0:return []
            failed=[x[5:-11].strip() for x in r.stdout.splitlines() if x.startswith('test ') and x.endswith(' ... FAILED')]
            if not failed:raise RuntimeError('No failing acceptance test: '+r.stdout[-1300:])
            return failed
        assert run()==[]
        results=[]
        for name,f,before,after in faults:
            path=d/'indexer/src'/f'{f}.rs';s=path.read_text();assert s.count(before)==1,(name,'anchor')
            path.write_text(s.replace(before,after))
            try:failed=run()
            finally:path.write_text(s)
            results.append({'mutant':name,'state':'killed' if failed else 'survived','failingTests':failed})
        a.output.write_text(json.dumps({'scope':scope,'command':' '.join(cmd),'baseline':'passed','mutations':results},indent=2)+'\n')
        if not all(r['state']=='killed' for r in results):raise SystemExit(1)
if __name__=='__main__':main()
