#!/usr/bin/env python3
"""Check standalone validity separately from the graph library; compile syntax only, never run source."""
import argparse,hashlib,json,re,subprocess
from pathlib import Path
PIN='0be8aa41994daa80a3f2262bed4c6ff12dc4494b'
def literal(up,name,title):
 s=subprocess.check_output(['git','-C',str(up),'show',f'{PIN}:__tests__/{name}.test.ts']).decode()
 marker="  it('"+title+"', () => {"
 if s.count(marker)!=1:raise ValueError('pinned declaration not found')
 m=re.search(r'const code = `([^`]+)`;',s.split(marker)[1])
 if not m or '${' in m[1] or '\n#' in m[1] or '\\' in m[1]:raise ValueError('not an isolated literal')
 return m[1]
def run(cxx,source):
 p=subprocess.run([cxx,'-std=c++17','-fsyntax-only','-x','c++','-'],input=source.encode(),capture_output=True,timeout=10)
 return dict(sha256=hashlib.sha256(source.encode()).hexdigest(),returncode=p.returncode,diagnostic=p.stderr.decode(errors='replace').splitlines()[:3])
if __name__=='__main__':
 p=argparse.ArgumentParser(description=__doc__);p.add_argument('upstream',type=Path);p.add_argument('output',type=Path);p.add_argument('--cxx',default='c++');a=p.parse_args()
 x=literal(a.upstream,'extraction','keeps only the real definition, dropping repeated forward decls')
 y=literal(a.upstream,'cpp-preparse-defusal','leaves non-declaration macro arguments untouched')
 pair=('friend class APXCharacter;', 'struct Friend { friend class APXCharacter; };')
 if x.count(pair[0])!=1:raise ValueError('control source drift')
 raw=run(a.cxx,x);scoped=run(a.cxx,x.replace(*pair));macro=run(a.cxx,y)
 if not raw['returncode'] or scoped['returncode'] or not macro['returncode']:raise ValueError('unexpected compiler result')
 out=dict(upstream=PIN,compiler=subprocess.check_output([a.cxx,'--version']).decode().splitlines()[0],scope='C++17 syntax-only. No templates or test code are executed. This is not a waiver for the two original red Rust bodies. No external macro definitions were provided.',original_global_friend=raw,corrected_scoped_friend=scoped,original_unbound_macros=macro)
 a.output.write_text(json.dumps(out,indent=2)+'\n')
