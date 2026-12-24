#!/usr/bin/env python3
"""Acquire only signed Debian trixie R/R6 package artifacts into an isolated SDK root."""
import argparse
import hashlib
import json
import lzma
from pathlib import Path
import re
import subprocess

BASE='https://deb.debian.org/debian/'
DIST='dists/trixie/'
INDEX='main/binary-amd64/Packages.xz'
KEYRING=Path('/usr/share/keyrings/debian-archive-keyring.pgp')
PACKAGES={'r-base-core','r-cran-r6'}


def sha(p):
    return hashlib.sha256(p.read_bytes()).hexdigest()


def fetch(url, dest, length=None):
    if not url.startswith(BASE):
        raise ValueError('unexpected public acquisition origin')
    subprocess.run(['curl','--fail','--silent','--show-error','--location','--proto','=https',
                    '--proto-redir','=https','--max-time','120','--output',dest,url],check=True)
    if length is not None and dest.stat().st_size != length:
        raise ValueError('signed archive length mismatch')


def records(index):
    with lzma.open(index,'rt',encoding='utf-8') as f:
        entry={}
        for line in f:
            if not line.strip():
                if entry:
                    yield entry
                    entry={}
            elif line[0] not in ' \t':
                k,v=line.split(':',1)
                entry[k]=v.strip()
        if entry:
            yield entry


def acquire(directory, output):
    directory.mkdir(parents=True,exist_ok=False)
    root=directory/'root';root.mkdir()
    release=directory/'InRelease'
    fetch(BASE+DIST+'InRelease',release)
    authenticated=directory/'Release'
    signed=subprocess.run(['sqv','--keyring',KEYRING,'--output',authenticated,'--cleartext',release],
                          check=True,text=True,capture_output=True)
    text=authenticated.read_text()
    assert re.search(r'^Codename: trixie$',text,re.M)
    # SHA256 block, not the weaker independent checksum lists.
    signed_sha=text.split('\nSHA256:\n',1)[1]
    matches=re.findall(r'^ ([a-f0-9]{64})\s+(\d+)\s+'+re.escape(INDEX)+r'$',signed_sha,re.M)
    assert len(matches)==1
    digest,length=matches[0]
    index=directory/'Packages.xz'
    fetch(BASE+DIST+'main/binary-amd64/by-hash/SHA256/'+digest,index,int(length))
    assert sha(index)==digest
    packages=[p for p in records(index) if p.get('Package') in PACKAGES]
    assert len(packages)==len(PACKAGES) and {p['Package'] for p in packages}==PACKAGES
    assert sum(int(x['Size']) for x in packages)<80*1024*1024
    evidence={}
    for p in packages:
        name=p['Package'];version=p['Version']
        filename=p['Filename']
        assert re.fullmatch(r'pool/main/r/r-(?:base|cran-r6)/[a-zA-Z0-9_.+~:-]+\.deb',filename)
        assert p['Architecture'] in {'amd64','all'}
        dest=directory/(name+'.deb')
        fetch(BASE+filename,dest,int(p['Size']))
        assert sha(dest)==p['SHA256']
        assert subprocess.check_output(['dpkg-deb','-f',dest,'Package'],text=True).strip()==name
        assert subprocess.check_output(['dpkg-deb','-f',dest,'Version'],text=True).strip()==version
        # The signed package's contents only: no postinst, package manager or
        # root privilege, and no modification of the host runtime.
        subprocess.run(['dpkg-deb','-x',dest,root],check=True)
        evidence[name]=dict(version=version,architecture=p['Architecture'],
                            public_url=BASE+filename,sha256=p['SHA256'],bytes=int(p['Size']),
                            installed_size_kib=int(p['Installed-Size']))
    release_fields={k:re.search('^'+k+': (.+)$',text,re.M).group(1)
                    for k in ('Origin','Label','Suite','Codename','Date')}
    receipt=dict(source='official signed Debian archive',release_url=BASE+DIST+'InRelease',
                 inrelease_sha256=sha(release),verified_release_sha256=sha(authenticated),
                 release_fields=release_fields,keyring_sha256=sha(KEYRING),
                 signed_key_fingerprints=re.findall(r'\b[A-F0-9]{40,64}\b',signed.stdout+signed.stderr),
                 index_url=BASE+DIST+'main/binary-amd64/by-hash/SHA256/'+digest,
                 index_sha256=digest,packages=evidence,
                 system_install=False,maintainer_scripts_executed=False)
    output.write_text(json.dumps(receipt,indent=2)+'\n')
    print({k:v['version'] for k,v in evidence.items()})


if __name__=='__main__':
    a=argparse.ArgumentParser(description=__doc__)
    a.add_argument('sdk',type=Path);a.add_argument('receipt',type=Path)
    p=a.parse_args();acquire(p.sdk.resolve(),p.receipt.resolve())
