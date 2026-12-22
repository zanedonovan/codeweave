"""Ask llvm-cov's own LCOV writer which source lines are unhit after merging all runs."""
from pathlib import Path
import collections,json,subprocess,sys,tempfile
def main():
 d,root=map(Path,sys.argv[1:]);combined=json.loads((d/'combined.json').read_text());obj=set()
 for line in (d/'build.jsonl').read_text().splitlines():
  if not line.startswith('{'):continue
  row=json.loads(line)
  if row.get('reason')!='compiler-artifact' or str(root) not in row.get('manifest_path',''):continue
  e=row.get('executable')
  if e and Path(e).is_file():obj.add(e)
  if 'custom-build' in row.get('target',{}).get('kind',[]):
   import os
   obj.update(n for n in row.get('filenames',[]) if os.access(n,os.X_OK))
 assert len(obj)==combined['workspace_executables']
 sys.path.insert(0,str(root/'verification/quality'));from coverage import llvm_dir
 llvm=llvm_dir()
 with tempfile.TemporaryDirectory(dir=d) as tmp:
  v=Path(tmp);merged=v/'all.profdata';files=v/'profiles.list';ps=sorted((d/'combined').glob('*.profraw'))
  assert len(ps)==combined['profile_process_files'];files.write_text('\n'.join(map(str,ps))+'\n')
  subprocess.run([llvm/'llvm-profdata','merge','-sparse','-f',files,'-o',merged],check=True)
  objects=sorted(obj);args=[llvm/'llvm-cov','export','--format=lcov','--skip-functions','--skip-branches','--skip-expansions',f'--instr-profile={merged}',objects[0]]
  for o in objects[1:]:args+=['--object',o]
  ranges={};discrepancies={};current=None
  proc=subprocess.Popen(args,stdout=subprocess.PIPE,text=True)
  for line in proc.stdout:
   line=line.rstrip('\n')
   if line.startswith('SF:'):
    full=Path(line[3:]).resolve()
    current=str(full.relative_to(root)) if full.is_relative_to(root) else None
    da={};lf=lh=None
   elif current and current in combined['per_file']:
    if line.startswith('DA:'):
     nr,hits,*_=map(int,line[3:].split(','));da[nr]=max(da.get(nr,0),hits)
    elif line.startswith('LF:'):lf=int(line[3:])
    elif line.startswith('LH:'):lh=int(line[3:])
    elif line=='end_of_record':
     totals=combined['per_file'][current]['lines']
     if (len(da),sum(n>0 for n in da.values()),lf,lh)!=(totals['total'],totals['hit'],totals['total'],totals['hit']):
      discrepancies[current]={'json':totals,'distinct_lcov':len(da),'nonzero_lcov':sum(n>0 for n in da.values()),'LF':lf,'LH':lh}
     else:ranges[current]=sorted(nr for nr,h in da.items() if h==0)
     current=None
  assert proc.wait()==0
 missing=set(combined['per_file'])-set(ranges)-set(discrepancies)
 result={'scope':'llvm-cov export --format=lcov on the identical objects and combined profile. Lists DA==0 only for files whose unique DA lines and LH/LF exactly match LLVM JSON line totals; it is not a new denominator. Inconsistent/unreported files explicitly excluded from line targeting. Branch gap instance/coordinate analysis is separate.','product_commit':combined['commit'],'objects':len(obj),'profiles':len(ps),'file_line_count_discrepancies':discrepancies,'files_without_lcov_record':sorted(missing),'zero_hit_lines':ranges}
 (d/'merged-line-gaps.json').write_text(json.dumps(result,separators=(',',':'))+'\n')
 print('matched file-total equality',len(ranges),'numeric discrepancies',len(discrepancies),'without record',len(missing))
if __name__=='__main__':main()
