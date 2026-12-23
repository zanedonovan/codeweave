"""Typecheck and inspect project-owned declarations using exact locally installed package bytes."""
import hashlib,json,shutil,subprocess,sys
from pathlib import Path
H=Path(__file__).resolve().parent/'runtime'
def sha(p):
 with open(p,'rb')as f:return hashlib.file_digest(f,'sha256').hexdigest()
def run(home):
 source=['package.json','package-lock.json','controllers.ts','features.ts','root.ts','tsconfig.json','check.cjs']
 hs={k:sha(H/k)for k in source};lock=json.loads((H/'package-lock.json').read_text())
 assert sha(home/'package-lock.json')==hs['package-lock.json']
 for n in source[2:]:shutil.copyfile(H/n,home/n)
 exact={}
 for n in ['@nestjs/core','@nestjs/common','typescript','rxjs','reflect-metadata']:
  dep=lock['packages']['node_modules/'+n];actual=json.loads((home/'node_modules'/n/'package.json').read_text());assert actual['version']==dep['version'];exact[n]={'version':actual['version'],'integrity':dep['integrity']}
 tsc=home/'node_modules/typescript/bin/tsc';subprocess.run(['node',tsc,'--project','tsconfig.json'],cwd=home,check=True)
 facts=json.loads(subprocess.check_output(['node','check.cjs'],cwd=home))
 sdk={f:sha(home/'node_modules'/f)for f in ['@nestjs/core/router/router-module.js','@nestjs/core/router/utils/flatten-route-paths.util.js','@nestjs/common/decorators/modules/module.decorator.js']}
 return dict(source_sha256=hs,packages=exact,sdk_sha256=sdk,observations=facts,script_sha256=sha(__file__))
if __name__=='__main__':
 home,out=map(lambda x:Path(x).resolve(),sys.argv[1:]);o=run(home);out.write_text(json.dumps(o,indent=2)+'\n');print(o['observations'])
