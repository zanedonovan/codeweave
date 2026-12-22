#!/usr/bin/env python3
"""Check a literal, pinned upstream ESM fixture with the installed upstream TypeScript compiler,
then compare corrected static-export rebind/park behavior through the actual native CLI."""
import argparse,hashlib,json,re,subprocess,tempfile
from pathlib import Path
PIN="0be8aa41994daa80a3f2262bed4c6ff12dc4494b"
def sha(b):return hashlib.sha256(b).hexdigest()
def main():
 p=argparse.ArgumentParser()
 for k in ("upstream","binary","out"):p.add_argument("--"+k,required=True,type=Path)
 a=p.parse_args();up=a.upstream.resolve();exe=a.binary.resolve()
 source=subprocess.check_output(["git","-C",up,"show",f"{PIN}:__tests__/sync.test.ts"]).decode()
 lit=source.split("describe('Sync rebinds or parks refs",1)[1].split('cg = CodeGraph',1)[0]
 base={k:v.replace('\\n','\n') for k,v in re.findall(r"await write\('([ab].ts)', `([^`]+)`\);",lit)}
 assert set(base)=={'a.ts','b.ts'}
 tsc=up/'node_modules/typescript/bin/tsc';out={}
 with tempfile.TemporaryDirectory() as tmp:
  tmp=Path(tmp);tree=tmp/'repo';tree.mkdir()
  cli=lambda *args:json.loads(subprocess.check_output([exe,'--repo','r','--db',tmp/'db','--json',*args]))
  def emit(files):
   for name,src in files.items():(tree/name).write_text(src)
  def compile_():
   r=subprocess.run(['node',tsc,'--noEmit','--strict','--skipLibCheck','--target','ES2022','--module','ESNext',*sorted(x.name for x in tree.glob('*.ts'))],cwd=tree,capture_output=True,text=True)
   return r.returncode,r.stdout.strip()
  def callers(file):
   r=cli('callers','greet','--file',file);src={e['from']['id'] for e in r['edges'] if e['kind']=='calls'};return [n['name'] for n in r['nodes'] if n['id'] in src]
  emit(base);rc,err=compile_();assert rc!=0 and 'TS2304' in err and "Cannot find name 'greet'" in err,err
  cli('index',tree);assert not callers('b.ts')
  out['literal']={'sourceSha256':{k:sha(v.encode()) for k,v in base.items()},'compilerExit':rc,'diagnostic':err,'nativeCallers':[]}
  good={"a.ts":"import {greet} from './api';\n"+base['a.ts'],"api.ts":"export {greet} from './b';\n","d.ts":base['b.ts']}
  emit(good);rc,err=compile_();assert rc==0,err;cli('sync',tree);assert callers('b.ts')==['run'] and callers('d.ts')==[]
  emit({'api.ts':"export {greet} from './d';\n"})
  a1=cli('sync',tree,'--path','api.ts');assert callers('d.ts')==['run'] and callers('b.ts')==[]
  (tree/'d.ts').unlink();a2=cli('sync',tree,'--path','d.ts');assert not callers('b.ts')
  emit({'d.ts':base['b.ts']});a3=cli('sync',tree,'--path','d.ts');assert callers('d.ts')==['run']
  stat=cli('status');assert stat['resolutionHealth']['pending']==0
  out['corrected']={'initialCompilationExit':rc,'sourceSha256':{k:sha(v.encode()) for k,v in good.items()},'movedImport':'api.ts -> d.ts','changedSourceFiles':[a1['sourceChanges'],a2['sourceChanges'],a3['sourceChanges']],'restoredCallers':callers('d.ts'),'decoyCallers':callers('b.ts'),'health':stat['resolutionHealth']}
 spec={'upstream':PIN,'suiteSha256':sha(source.encode()),'runnerSha256':sha(Path(__file__).read_bytes()),'binarySha256':sha(exe.read_bytes()),'typescript':subprocess.check_output(['node',tsc,'--version']).decode().strip(),**out};a.out.write_text(json.dumps(spec,indent=2)+'\n');print('literal compiler rejection and corrected scoped rebind/delete/restore verified')
if __name__=='__main__':main()
