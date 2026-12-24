#!/usr/bin/env python3
"""Bounded deterministic local cache of byte/mode-verified public SDK subset.
No SDK binary tracked or published. Restore only from a prior authenticated receipt.
"""
import argparse,hashlib,json,os,shutil,stat,subprocess,tarfile,tempfile
from pathlib import Path,PurePosixPath
from fixtures import sha
from sdk import EXACT,LINKS,selected,regular_record,link_record,tree_digest
CAP=190_000_000
RESERVE=2**30
SIZE=667_684_919
COUNT=516

def verify_tree(root):
    entries={}; total=0
    for p in root.rglob('*'):
        name=p.relative_to(root).as_posix()
        if p.is_symlink():
            target=os.readlink(p);assert LINKS.get(name)==target and p.resolve().is_relative_to(root.resolve()) and p.exists();entries[name]=link_record(name,target)
        elif p.is_file():
            assert selected(name);mode=stat.S_IMODE(p.stat().st_mode);assert mode in (0o644,0o755);size=p.stat().st_size;total+=size
            entries[name]=regular_record(name,mode,size,sha(p))
        else: assert p.is_dir()
    assert len(entries)==COUNT+len(LINKS) and total==SIZE and EXACT<=entries.keys() and LINKS.keys()<=entries.keys()
    return tree_digest(entries)

def readback(archive,sdk_receipt,dest=None):
    sdk=json.loads(sdk_receipt.read_text());entries={};seen=set();total=0;links=[]
    if dest is not None:
        assert not dest.exists() and shutil.disk_usage(dest.parent).free>=SIZE+RESERVE+32*2**20
        dest.mkdir()
    assert 0<archive.stat().st_size<=CAP
    with subprocess.Popen(['zstd','-q','-d','-c','--',archive],stdout=subprocess.PIPE)as p:
        with tarfile.open(fileobj=p.stdout,mode='r|')as t:
            for m in t:
                x=PurePosixPath(m.name);assert not x.is_absolute() and x.parts[0]=='sdk' and '..' not in x.parts
                name='/'.join(x.parts[1:]);assert name not in seen;seen.add(name)
                if m.isfile():
                    assert selected(name) and m.mode in (0o644,0o755);total+=m.size;assert total<=SIZE
                    digest=hashlib.sha256();handle=None
                    try:
                        if dest is not None:
                            out=dest/name;out.parent.mkdir(parents=True,exist_ok=True);handle=out.open('xb')
                        with t.extractfile(m)as f:
                            n=0
                            while True:
                                b=f.read(2**20)
                                if not b:break
                                n+=len(b);digest.update(b)
                                if handle: handle.write(b)
                            assert n==m.size
                    finally:
                        if handle: handle.close()
                    if dest is not None:out.chmod(m.mode); assert shutil.disk_usage(dest).free>=RESERVE
                    entries[name]=regular_record(name,m.mode,m.size,digest.hexdigest())
                elif m.issym():
                    assert LINKS.get(name)==m.linkname;links.append((name,m.linkname));entries[name]=link_record(name,m.linkname)
                else: assert m.isdir()
        assert p.wait()==0
    assert len(entries)==COUNT+len(LINKS) and total==SIZE and len(links)==len(LINKS) and EXACT<=entries.keys()
    digest=tree_digest(entries);assert digest==sdk['selected_tree_digest_sha256']
    if dest is not None:
        # Reject symlinks until every regular path has been safely written.
        for name,target in links:
            out=dest/name;out.parent.mkdir(parents=True,exist_ok=True);out.symlink_to(target);assert out.exists() and out.resolve().is_relative_to(dest.resolve())
        assert verify_tree(dest)==digest and sha(dest/'usr/bin/swift-frontend')==sdk['compiler_sha256'] and sha(dest/'usr/bin/swift-driver')==sdk['driver_sha256']
    return digest

def pack(root,receipt,cache):
    sdk=json.loads(receipt.read_text());digest=verify_tree(root);assert digest==sdk['selected_tree_digest_sha256'];assert root.name=='sdk'
    assert not cache.exists();cache.mkdir();out=cache/'swift-sdk-subset.tar.zst'
    with subprocess.Popen(['tar','--sort=name','--format=gnu','--mtime=@0','--owner=0','--group=0','--numeric-owner','-C',root.parent,'-cf','-','sdk'],stdout=subprocess.PIPE)as tar:
        with subprocess.Popen(['zstd','-q','-T1','-3','-c'],stdin=tar.stdout,stdout=subprocess.PIPE)as zstd:
            tar.stdout.close()
            with out.open('xb')as f:
                n=0
                while True:
                    b=zstd.stdout.read(2**20)
                    if not b:break
                    n+=len(b);assert n<=CAP;f.write(b)
                assert zstd.wait()==0
            assert tar.wait()==0
    assert readback(out,receipt)==digest
    for name,key in [('archive.sig','signature_sha256'),('official-key.asc','key_sha256')]:
        origin=root.parent/name;assert sha(origin)==sdk[key];shutil.copyfile(origin,cache/name);assert sha(cache/name)==sdk[key]
    shutil.copyfile(receipt,cache/'sdk.json')
    observed=dict(cache_sha256=sha(out),compressed_bytes=out.stat().st_size,selected_tree_digest_sha256=digest,authenticated_receipt_sha256=sha(receipt),archive_sha256=sdk['archive_sha256'],signer_fingerprint=sdk['signer_fingerprint'],cache_driver_sha256=sha(Path(__file__)),compiler_sha256=sdk['compiler_sha256'],members=COUNT,regular_bytes=SIZE,links=len(LINKS),scope='local-only compressed identical authenticated public compiler subset, exact byte/mode/link readback; original full archive not retained')
    (cache/'cache.json').write_text(json.dumps(observed,indent=2)+'\n');return observed

def restore(cache,dest):
    report=json.loads((cache/'cache.json').read_text());archive=cache/'swift-sdk-subset.tar.zst';receipt=cache/'sdk.json';sdk=json.loads(receipt.read_text())
    assert sha(archive)==report['cache_sha256'] and archive.stat().st_size==report['compressed_bytes'] and sha(receipt)==report['authenticated_receipt_sha256']
    assert sha(cache/'archive.sig')==sdk['signature_sha256'] and sha(cache/'official-key.asc')==sdk['key_sha256']
    assert readback(archive,receipt,dest)==report['selected_tree_digest_sha256']
    version=subprocess.check_output([dest/'usr/bin/swift-frontend','--version'],text=True).strip();assert version==sdk['version'];return version
if __name__=='__main__':
    a=argparse.ArgumentParser(description=__doc__);sub=a.add_subparsers(dest='command',required=True);p=sub.add_parser('pack');p.add_argument('sdk',type=Path);p.add_argument('sdk_receipt',type=Path);p.add_argument('cache',type=Path);p=sub.add_parser('restore');p.add_argument('cache',type=Path);p.add_argument('destination',type=Path);v=a.parse_args()
    if v.command=='pack': print(json.dumps(pack(v.sdk.resolve(),v.sdk_receipt.resolve(),v.cache.resolve()),indent=2))
    else: print(restore(v.cache.resolve(),v.destination.resolve()))
