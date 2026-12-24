"""Bound official npm SDK extraction for inert local QA, no npm install/scripts."""
import argparse,base64,hashlib,io,json,os,subprocess,tarfile,urllib.parse
from pathlib import Path,PurePosixPath
PINS={'zustand':'4.5.7','react':'18.3.1','use-sync-external-store':'1.2.2','loose-envify':'1.4.0','js-tokens':'4.0.0','@types/react':'18.3.12','@types/prop-types':'15.7.13','csstype':'3.1.3','@types/use-sync-external-store':'0.0.6'}
MAX_ARCHIVE=8*1024*1024;MAX_UNPACKED=24*1024*1024;MAX_TOTAL=48*1024*1024
def sha(b):return hashlib.sha256(b).hexdigest()
def get(url,path,limit):
 u=urllib.parse.urlparse(url);assert u.scheme=='https' and u.hostname=='registry.npmjs.org' and not u.username and not u.password and not u.query and not u.fragment
 subprocess.run(['curl','--proto','=https','--tlsv1.2','--fail','--silent','--show-error','--max-time','60','--max-filesize',str(limit),url,'-o',path],check=True)
 b=path.read_bytes();assert len(b)<=limit;return b
def install(root,offline=False):
 root=root.resolve();root.mkdir(exist_ok=True,parents=True);arc=root/'archives';arc.mkdir(exist_ok=True);mods=root/'node_modules';mods.mkdir(exist_ok=True);rows=[];total=0
 for name,version in PINS.items():
  stem=name.replace('/','_').replace('@','');meta=arc/(stem+'.json');pkg=arc/(stem+'.tgz');url='https://registry.npmjs.org/'+urllib.parse.quote(name,safe='')+'/'+version
  raw=meta.read_bytes()if offline or meta.is_file()else get(url,meta,2*1024*1024);md=json.loads(raw);assert md['name']==name and md['version']==version
  dist=md['dist'];url=dist['tarball'];u=urllib.parse.urlparse(url);assert u.scheme=='https' and u.hostname=='registry.npmjs.org' and not u.query and not u.fragment
  data=pkg.read_bytes()if offline or pkg.is_file()else get(url,pkg,MAX_ARCHIVE);assert len(data)<=MAX_ARCHIVE and dist['integrity']=='sha512-'+base64.b64encode(hashlib.sha512(data).digest()).decode(),name
  dest=mods/name;dest.mkdir(exist_ok=True,parents=True);size=0;entries=0;observed_root=None
  with tarfile.open(fileobj=io.BytesIO(data),mode='r:gz')as t:
   for e in t:
    p=PurePosixPath(e.name);archive_root=name.split('/')[-1] if name.startswith('@types/') else 'package';assert not p.is_absolute()and p.parts and p.parts[0] in ('package',archive_root)and '..'not in p.parts and e.name.find('\\')<0
    if observed_root is None:observed_root=p.parts[0]
    assert p.parts[0]==observed_root
    if len(p.parts)==1:assert e.isdir();continue
    f=dest.joinpath(*p.parts[1:]);assert f.resolve().is_relative_to(dest.resolve()) and not f.is_symlink()
    if e.isdir():f.mkdir(exist_ok=True,parents=True);continue
    assert e.isfile()and not e.islnk()and not e.issym() and e.size<=MAX_UNPACKED
    size+=e.size;entries+=1;assert size<=MAX_UNPACKED and entries<=10000
    b=t.extractfile(e).read();assert len(b)==e.size;f.parent.mkdir(exist_ok=True,parents=True);f.write_bytes(b)
  total+=size;assert total<=MAX_TOTAL
  p=json.loads((dest/'package.json').read_text());assert p['name']==name and p['version']==version
  rows.append(dict(name=name,version=version,metadata_url='https://registry.npmjs.org/'+urllib.parse.quote(name,safe='')+'/'+version,metadata_sha256=sha(raw),artifact_url=url,artifact_integrity=dist['integrity'],artifact_sha256=sha(data),archive_bytes=len(data),unpacked_bytes=size,files=entries,dependencies=md.get('dependencies',{}),peer_dependencies=md.get('peerDependencies',{})))
  print(name,version,'verified',len(data),size,flush=True)
 return dict(driver_sha256=sha(Path(__file__).read_bytes()),sdk_version='zustand@4.5.7',scope='Verified official npm archive metadata and SHA512 integrity, isolated no scripts or application code. Only inert fixture QA, not product runtime dependency.',packages=rows,total_unpacked_bytes=total)
if __name__=='__main__':
 p=argparse.ArgumentParser();p.add_argument('sdk',type=Path);p.add_argument('out',type=Path);p.add_argument('--offline',action='store_true');a=p.parse_args();r=install(a.sdk,a.offline);a.out.write_text(json.dumps(r,indent=2)+'\n')
