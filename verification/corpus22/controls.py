"""Checked temporary checkout only; graph admission isn't inferred from a search result or a positive watcher log."""
import argparse,contextlib,hashlib,json,os,signal,sqlite3,subprocess,tempfile,time
from pathlib import Path

def sha(p):
 with open(p,'rb') as f:return hashlib.file_digest(f,'sha256').hexdigest()
@contextlib.contextmanager
def reader(db):
 with contextlib.closing(sqlite3.connect(db.resolve().as_uri()+'?mode=ro',uri=True,isolation_level=None)) as c:
    c.execute('begin');yield c

def graph(c):
 revision,=c.execute("select revision from repo where id='r'").fetchone()
 files=list(c.execute("select path,language,json_extract(data,'$.contentHash') from file where repo='r' order by 1"))
 assert c.execute("select count(*) from file where source is not null").fetchone()==(0,)
 rows=list(c.execute("select path,name,kind,start_line,end_line from node where repo='r' order by 1,2,3,4,5"))
 edges=list(c.execute("select src,dst,kind,line,col,provenance from edge where repo='r' order by 1,2,3,4,5,6"))
 return revision,{p for p,_,_ in files},hashlib.sha256(json.dumps([files,rows,edges]).encode()).hexdigest()

def flags():
 env={k:v for k,v in os.environ.items() if not k.startswith(('GIT_','SPANNERCG_','CODEWEAVE_'))}
 env.update(GIT_CONFIG_NOSYSTEM='1',GIT_CONFIG_GLOBAL=os.devnull,SPANNERCG_NO_WATCH='0')
 return env

def run(cli,baseline=False):
 with tempfile.TemporaryDirectory() as work:
    area=Path(work).resolve();root=area/'checkout';root.mkdir();home=area/'home';home.mkdir()
    db=area/'a.sqlite';db2=area/'b.sqlite';env={**flags(),'HOME':str(home),'XDG_CONFIG_HOME':str(home)}
    def cmd(*args,db=db,ok=True):
      r=subprocess.run([cli,'--repo','r','--db',db,*args],cwd=root,env=env,capture_output=True,timeout=40)
      if not ok:
       assert r.returncode!=0 and not r.stdout;return r.stderr.decode()
      if r.returncode:raise ValueError(r.stderr.decode()[-1500:])
      return json.loads(r.stdout)
    def write(p,s):
       f=root/p;f.parent.mkdir(exist_ok=True,parents=True);f.write_text(s)
    types=['.spannercg','nested/.spannercg-win','.spannercg-wsl','.spannercg-notes','Tools','Other','src']
    for d in types:write(d+'/candidate.ts','export function marker() {}\n')
    write('src/skip.ts','export const hiddenByPreview=1;\n')
    write('Tools/drop.ts','export function explicitlyExcluded() {}\n')
    write('impl/service.go','package impl\nfunc MarkShared() int { return 1 }\n')
    write('generated/mock_service.go','package generated\nfunc MarkShared() int { return 2 }\n')
    write('.gitignore','Tools/\nOther/\n')
    conf={'repoId':'r','include':['Tools/','.spannercg-wsl/'], 'exclude':['Tools/drop.ts']}
    config=root/'spannercg.json';config.write_text(json.dumps(conf))
    subprocess.run(['git','init','-q'],cwd=root,env=env,check=True)
    stats=cmd('census','.')
    pub=cmd('index','.');assert pub['published']
    with reader(db) as cx:g=graph(cx)
    leak={'nested/.spannercg-win/candidate.ts','.spannercg-wsl/candidate.ts'}
    assert g[1] & {'Other/candidate.ts','Tools/drop.ts','.spannercg/candidate.ts'}==set()
    assert {'.spannercg-notes/candidate.ts','Tools/candidate.ts'}.issubset(g[1])
    if baseline:
       assert g[1]&leak==leak and stats['totalGenerated']==0
       return {'actual_published_runtime_source_paths':sorted(g[1]&leak),'census_generated':stats['totalGenerated'],'archive_file_count':len(g[1])}
    assert not g[1]&leak and stats['totalGenerated']==1 and stats['rolesByLanguage']['go']=={'code':1,'generated':1,'fixture':0,'test':0}
    assert stats['indexableFiles']==len(g[1])
    for name in leak:assert cmd('scope','.','--path',name)['ignored']
    for name in ['Tools/','Tools/candidate.ts','.spannercg-notes/candidate.ts']:assert not cmd('scope','.','--path',name)['ignored']
    for name in ['Other/','Tools/drop.ts']:assert cmd('scope','.','--path',name)['ignored']
    names=[n['filePath'] for n in cmd('query','MarkShared')['nodes'] if n['name']=='MarkShared']
    assert names[:2]==['impl/service.go','generated/mock_service.go'],names
    preview=cmd('census','--preview','--preview-exclude','src/','--preview-exclude','!src/','--preview-exclude','src/skip.ts','.')
    assert (preview['indexableFiles'],preview['preview']['admittedFiles'],preview['preview']['projectedFiles'],preview['written'])==(len(g[1]),len(g[1]),len(g[1])-1,False)
    with reader(db) as old:
       before=graph(old);assert before==g
       raw=config.read_bytes();assert raw==json.dumps(conf).encode()
       outside=area/'external-config';outside.write_bytes(b'{"include":["Other/"]}')
       config.unlink();config.symlink_to(outside)
       assert cmd('sync','.',ok=False);assert outside.read_bytes()==b'{"include":["Other/"]}'
       with reader(db) as fresh:assert graph(fresh)==before==graph(old)
       config.unlink();conf['include'].append('Other/');config.write_text(json.dumps(conf))
       now=cmd('sync','.');assert now['published']
       with reader(db) as fresh:after=graph(fresh)
       assert after[1]==before[1]|{'Other/candidate.ts'} and graph(old)==before and after[0]!=before[0]
       cmd('index','.',db=db2)
       with reader(db2) as shadow:assert graph(shadow)==after
    assert not (area/'.gitignore').exists()
    log=area/'log';watcher=None
    def wait(fn):
       deadline=time.monotonic()+15
       while time.monotonic()<deadline:
           if watcher.poll() is not None:raise AssertionError('watcher exited '+log.read_text()[-800:])
           if fn():return
           time.sleep(.05)
       raise AssertionError('watcher deadline '+log.read_text()[-800:])
    with log.open('wb') as out:
       watcher=subprocess.Popen([cli,'--repo','r','--db',db,'watch','.', '--debounce-ms','75','--reconcile-secs','3600'],stdout=subprocess.DEVNULL,stderr=out,cwd=root,env=env)
       try:
        wait(lambda:'watch ready' in log.read_text())
        write('.spannercg-wsl/candidate.ts','export function MustNotPublish() {}\n')
        write('.spannercg-notes/candidate.ts','export function MustPublish() {}\n')
        def observed():
           with reader(db) as c:
              return c.execute("select count(*) from node where repo='r' and name='MustPublish' and path='.spannercg-notes/candidate.ts'").fetchone()==(1,)
        wait(observed)
        with reader(db) as c:
           watched=graph(c)
           assert not c.execute("select count(*) from node where name='MustNotPublish'").fetchone()[0] and not watched[1]&leak
        # A controlled directory invalidation causes full policy reevaluation.
        config.write_text(json.dumps({**conf,'exclude':['Tools/drop.ts','.spannercg-notes/']}))
        def gone():
           with reader(db) as c:return '.spannercg-notes/candidate.ts' not in graph(c)[1]
        wait(gone)
        with reader(db) as c:final=graph(c);assert final[1]==watched[1]-{'.spannercg-notes/candidate.ts'}
       finally:
         if watcher.poll() is None:watcher.send_signal(signal.SIGTERM)
         watcher.wait(timeout=12)
    assert watcher.returncode==0
    return {'reserved_source_paths_in_archive':[],'ordinary_prefix_projected':True,'actual_files':stats['indexableFiles'],'preview_files':preview['preview']['projectedFiles'],'sql_ranked_exact_duplicates':names[:2],'nested_mock_census_count':1,'pinned_graph_preserved_during_fault_and_repair':True,'new_graph_equal_to_second_fresh_archive':True,'source_retention':False,'watch_mutation_and_explicit_config_change_observed':True,'symlink_config_failed_without_alias_write':True}
if __name__=='__main__':
 p=argparse.ArgumentParser(description=__doc__);p.add_argument('--cli',required=True,type=Path);p.add_argument('--out',required=True,type=Path);p.add_argument('--baseline',action='store_true');a=p.parse_args();exe=a.cli.resolve();v=run(exe,a.baseline);v.update(cli_sha256=sha(exe),script_sha256=sha(Path(__file__)));a.out.write_text(json.dumps(v,indent=2)+'\n');print(v)
