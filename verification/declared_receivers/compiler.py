#!/usr/bin/env python3
"""Compile (never execute) the original #645 C++ fixture TUs and report diagnostics.

Positive bodies must compile. The original third project deliberately invokes a
nonexistent method and is kept as a rejected source, not a valid translation unit.
"""
import argparse, hashlib, json, os, re, subprocess, tempfile
from pathlib import Path
PIN='0be8aa41994daa80a3f2262bed4c6ff12dc4494b'
LABEL="describe('C++ chained-call receiver resolution (#645)'"
def probe(up):
 blob=subprocess.check_output(['git','-C',up,'show',PIN+':__tests__/resolution.test.ts'])
 s=blob.decode();assert s.count(LABEL)==1
 region=s.split(LABEL,1)[1].split("  describe('C++ explicit operator-call resolution",1)[0]
 projects=region.split('await indexCpp({')[1:];assert len(projects)==3
 out={'upstream':PIN,'suite_sha256':hashlib.sha256(blob).hexdigest(),
      'compiler':subprocess.check_output(['c++','--version'],text=True).splitlines()[0],
      'mode':'C++17 syntax-only; system headers on this machine; source never executed','projects':[]}
 for case,pr in zip([3414,3440,3481],projects):
  files=re.findall(r"'([a-z]+\.(?:cpp|hpp))': `([^`]+)`",pr.split('      });',1)[0]);assert len(files)==3 and len(dict(files))==3
  with tempfile.TemporaryDirectory() as work:
   d=Path(work)
   for name,src in files:(d/name).write_text(src)
   cmd=['c++','-std=c++17','-fsyntax-only','app.cpp','impl.cpp']
   obs=subprocess.run(cmd,cwd=d,capture_output=True,text=True,timeout=30,env=dict(os.environ,LC_ALL='C'))
   raw=(obs.stdout+obs.stderr).strip();assert (obs.returncode==0)==(case!=3481),(case,raw)
   if case==3481:assert 'onlyOther' in raw
   out['projects'].append({'original_site':case,'command':cmd,'files':{n:hashlib.sha256(t.encode()).hexdigest() for n,t in files},'status':obs.returncode,'diagnostic':raw})
 return out
if __name__=='__main__':
 p=argparse.ArgumentParser(description=__doc__);p.add_argument('upstream',type=Path);p.add_argument('output',type=Path);a=p.parse_args()
 a.output.write_text(json.dumps(probe(a.upstream),indent=2)+'\n')
