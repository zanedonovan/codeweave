#!/usr/bin/env python3
"""Authenticate the approved official Swift archive and exact selected existing subset.
No fetch, install, executable loading, or arbitrary archive extraction here.
"""
import argparse,hashlib,json,os,posixpath,stat,subprocess,tarfile
from pathlib import Path,PurePosixPath
from fixtures import sha
ROOT='swift-6.4.4-RELEASE-debian13'
URL='https://download.swift.org/swift-6.4.4-release/debian13/swift-6.4.4-RELEASE/swift-6.4.4-RELEASE-debian13.tar.gz'
KEY_URL='https://www.swift.org/keys/release-key-swift-6.x.asc'
FPR='52BB7E3DE28A71BE22EC05FFEF80A866B47A981F'
EXPECTED={'archive.tar.gz':'201f8c92f8e44b1553d0491f6a4eb411f92266c2ff6d875c6293342fdda9e767','archive.sig':'6f3474b17d483ce362684604e60450cddcf1fad881c7bfe847a1f36a4d9a3033','official-key.asc':'2ada84351b77be3a832bfb612c64cf3e22399c933645c490bab1f9fe18f3c229'}
EXACT={'usr/bin/swift-frontend','usr/bin/swift-driver','usr/bin/swift-demangle','usr/lib/libswiftDemangle.so'}
PREFIX=('usr/lib/swift/linux/','usr/lib/swift/shims/','usr/lib/swift/dispatch/','usr/lib/swift/Block/','usr/lib/clang/21/include/')
LINKS={'usr/bin/swift':'swift-driver','usr/bin/swiftc':'swift-driver','usr/lib/swift/clang':'../clang/21'}
def selected(r): return r in EXACT or r.startswith(PREFIX) or (r.startswith('usr/lib/swift/host/compiler/') and r.endswith('.so'))
def regular_record(name,mode,size,digest):
    return json.dumps(['file',name,mode,size,digest],separators=(',',':')).encode()+b'\n'
def link_record(name,target):
    return json.dumps(['link',name,target],separators=(',',':')).encode()+b'\n'
def tree_digest(records):
    return hashlib.sha256(b''.join(records[k]for k in sorted(records))).hexdigest()
def verify(d):
    archive=d/'archive.tar.gz'; sdk=d/'sdk'
    assert archive.stat().st_size==1124327533 and all(sha(d/k)==v for k,v in EXPECTED.items())
    verified=subprocess.check_output(['sqv','--keyring',d/'official-key.asc','--signature-file',d/'archive.sig',archive],text=True).strip()
    assert verified==FPR
    expected=set(); digest=hashlib.sha256(); entries={}; expanded=subset=0; observed_links=0; seen=set(); members=0
    # Verify extracted regular bytes against actual official archive members, not merely names or a pre-existing tool version.
    with tarfile.open(archive,'r|gz') as t:
        for m in t:
            p=PurePosixPath(m.name); assert not p.is_absolute() and p.parts[0]==ROOT and '..' not in p.parts
            r='/'.join(p.parts[1:]); assert r not in seen; seen.add(r); members+=1
            if m.isfile():
                expanded+=m.size
                if selected(r):
                    local=sdk/r; assert local.is_file() and not local.is_symlink() and local.resolve().is_relative_to(sdk.resolve()) and local.stat().st_size==m.size
                    with t.extractfile(m) as f: a=hashlib.file_digest(f,'sha256').hexdigest()
                    assert sha(local)==a and m.mode in (0o644,0o755) and stat.S_IMODE(local.stat().st_mode)==m.mode
                    entries[r]=regular_record(r,m.mode,m.size,a)
                    expected.add(r); subset+=m.size
                    digest.update(r.encode()+b'\0'+a.encode()+b'\n')
            elif m.issym() or m.islnk():
                target=posixpath.normpath(posixpath.join(posixpath.dirname(m.name),m.linkname)) if m.issym() else posixpath.normpath(m.linkname)
                assert not target.startswith('/') and target.split('/')[0]==ROOT
                if r in LINKS:
                    assert m.issym() and m.linkname==LINKS[r] and (sdk/r).is_symlink() and os.readlink(sdk/r)==m.linkname and (sdk/r).resolve().is_relative_to(sdk.resolve())
                    observed_links+=1;entries[r]=link_record(r,m.linkname);digest.update(r.encode()+b'\0'+m.linkname.encode()+b'\n')
            else: assert m.isdir()
    assert members==2534 and expanded==3768480477 and subset==667684919 and len(expected)==516 and observed_links==3 and EXACT<=expected
    compiler=sdk/'usr/bin/swift-frontend'; driver=sdk/'usr/bin/swift-driver'
    version=subprocess.check_output([compiler,'--version'],text=True).strip(); assert version.startswith('Swift version 6.4.4 (swift-6.4.4-RELEASE)')
    return dict(official_release='https://www.swift.org/install/linux/debian/13/',official_signing_keys='https://www.swift.org/keys/active/',archive_url=URL,signature_url=URL+'.sig',signer_fingerprint=verified,key_url=KEY_URL,archive_sha256=EXPECTED['archive.tar.gz'],signature_sha256=EXPECTED['archive.sig'],key_sha256=EXPECTED['official-key.asc'],compressed_bytes=archive.stat().st_size,archive_entries=members,regular_expanded_bytes=expanded,verified_subset_bytes=subset,verified_subset_members=len(expected),verified_subset_links=observed_links,verified_subset_digest_sha256=digest.hexdigest(),selected_tree_digest_sha256=tree_digest(entries),compiler_sha256=sha(compiler),driver_sha256=sha(driver),version=version,verification='actual Sequoia OpenPGP and exact selected regular member byte hashes; approved official compiler only',system_install=False)
if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('isolated',type=Path);p.add_argument('output',type=Path);a=p.parse_args();d=verify(a.isolated.resolve());d['verification_driver_sha256']=sha(Path(__file__));a.output.write_text(json.dumps(d,indent=2)+'\n');print(d['version'],d['verified_subset_bytes'],d['verified_subset_members'])
