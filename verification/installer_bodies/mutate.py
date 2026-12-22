"""Compile two unchanged production FD traversal functions and introduce three specific faults in isolation."""
import argparse,hashlib,json,os,shutil,subprocess,tempfile,tomllib
from pathlib import Path
ROOT=Path(__file__).resolve().parents[2]
SRC=ROOT/'crates/cli/src/lifecycle/config/discovery.rs'
ANCHORS=(
    ("root-prefix-link","OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC","OFlags::RDONLY | OFlags::DIRECTORY | OFlags::CLOEXEC","rejects_symlink_before_root"),
    ("nested-file-link","OFlags::RDONLY | OFlags::CLOEXEC | OFlags::NOFOLLOW | OFlags::NONBLOCK","OFlags::RDONLY | OFlags::CLOEXEC | OFlags::NONBLOCK","rejects_symlink_leaf"),
    ("foreign-hardlink","md.is_file() && md.nlink() == 1","md.is_file()","rejects_hardlinked_file"))
TESTS="""
#[cfg(test)] mod guards {
 use super::*; use std::fs; use std::os::unix::fs::symlink;
 #[test] fn rejects_symlink_before_root(){let t=tempfile::tempdir().unwrap();let r=t.path().canonicalize().unwrap();fs::create_dir_all(r.join("actual/home")).unwrap();symlink(r.join("actual"),r.join("alias")).unwrap();assert!(open_profile_root(&r.join("alias/home")).is_err());}
 #[test] fn rejects_symlink_leaf(){let t=tempfile::tempdir().unwrap();let r=t.path().canonicalize().unwrap();fs::write(r.join("real"),"").unwrap();symlink(r.join("real"),r.join("alias")).unwrap();assert!(scoped_file(&open_profile_root(&r).unwrap(),"alias").is_err());}
 #[test] fn rejects_hardlinked_file(){let t=tempfile::tempdir().unwrap();let r=t.path().canonicalize().unwrap();fs::write(r.join("real"),"").unwrap();fs::hard_link(r.join("real"),r.join("also")).unwrap();assert!(scoped_file(&open_profile_root(&r).unwrap(),"also").is_err());}
}
"""
def main():
    q=argparse.ArgumentParser(description=__doc__);q.add_argument('out',type=Path);a=q.parse_args()
    full=SRC.read_bytes();s=full.decode();start=s.index('#[cfg(unix)]\nfn open_profile_root');end=s.index('#[cfg(not(unix))]',start);target=s[start:end]
    rows=tomllib.loads((ROOT/'Cargo.lock').read_text())['package']
    deps={k:next(row['version'] for row in rows if row['name']==k and (k!='rustix' or row['version'].startswith('1.'))) for k in ('anyhow','rustix','tempfile')}
    tested=[]
    with tempfile.TemporaryDirectory() as work:
        d=Path(work);src=d/'src';src.mkdir();file=src/'lib.rs'
        (d/'Cargo.toml').write_text('[package]\nname="profile-fd-guard-mutants"\nversion="0.0.0"\nedition="2021"\n[dependencies]\n'+''.join(k+'={version="='+v+'"'+(', features=["fs"]' if k=='rustix' else '')+'}\n' for k,v in deps.items()))
        env=dict(os.environ,CARGO_TARGET_DIR=str(d/'target'),CARGO_INCREMENTAL='0',CARGO_NET_OFFLINE='true')
        write=lambda text:file.write_text('use anyhow::{bail,Context,ensure,Result};use std::path::Path;\n'+text+TESTS)
        write(target);subprocess.run(['cargo','generate-lockfile','--offline'],cwd=d,env=env,check=True)
        for label,old,new,name in ANCHORS:
            if target.count(old)!=1:raise ValueError('mutation site changed: '+label)
            def run():
                p=subprocess.run(['cargo','test','--locked','--offline','guards::'+name,'--','--exact'],cwd=d,env=env,capture_output=True,text=True,timeout=180)
                if p.returncode==0 and '1 passed; 0 failed' in p.stdout:return 'passed'
                if p.returncode!=0 and 'test guards::'+name+' ... FAILED' in p.stdout:return 'killed'
                raise ValueError('unviable '+label+': '+(p.stderr+p.stdout)[-1700:])
            if run()!='passed':raise ValueError('original guard failed')
            try:write(target.replace(old,new));result=run()
            finally:write(target)
            tested.append(dict(name=label,baseline='passed',mutation=result))
    a.out.write_text(json.dumps(dict(linux_scope='Two actual Rust directory/file authority functions compiled in an isolated crate, not the entire CLI.',full_source_sha256=hashlib.sha256(full).hexdigest(),selected_functions_sha256=hashlib.sha256(target.encode()).hexdigest(),results=tested),indent=2)+'\n')
    print(tested);return int(not all(x['mutation']=='killed' for x in tested))
if __name__=='__main__':raise SystemExit(main())
