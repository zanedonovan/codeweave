"""One unmodified four-edge projected family before/after, plus corrected counterpart. Does not adjust the 81-case policy."""
import hashlib,importlib.util,json,os,subprocess,sys,tempfile
from pathlib import Path
from evidence import H,sha,original,corrected,put
F=H.parent/'quality/framework_matrix.py'
sp=importlib.util.spec_from_file_location('framework_matrix',F);f=importlib.util.module_from_spec(sp);sp.loader.exec_module(f)
def measure(up,old,new):
    assert subprocess.check_output(['git','-C',up,'rev-parse','HEAD'],text=True).strip()==f.PIN
    producer=H.parent/'quality/original_fixtures.cjs'
    samples=json.loads(subprocess.check_output(['node',producer,up,'--all-static']))
    [sample]=[r for r in samples if r['suite']=='spring-event-synthesizer.test.ts' and 'every listener form' in r['test']]
    assert sample['files']==original()
    cases={}
    for mode,files in [('literal',sample['files']),('corrected',corrected())]:
        with tempfile.TemporaryDirectory()as d:
            home=Path(d);src=home/'src';put(src,files)
            env=dict(os.environ,HOME=str(home),XDG_CONFIG_HOME=str(home),SPANNERCG_NO_DAEMON='1',SPANNERCG_WORKERS='1',SPANNERCG_KERNEL='0')
            subprocess.run(['node',up/'dist/bin/codegraph.js','index',src,'--quiet'],env=env,check=True,capture_output=True,timeout=60)
            _,s,_=f.read(src/'.spannercg/spannercg.db',False);wanted=s['spring-event'];assert len(wanted)==4
            results={}
            for name,bin in [('previous',old),('current',new)]:
                db=home/(name+'.sqlite');args=[bin,'--json','--db',db,'--repo','r','index',src]
                subprocess.run(args,capture_output=True,check=True,env=env|({'LLVM_PROFILE_FILE':'/dev/null'} if name=='previous'else{}),timeout=60)
                graph,labels,_=f.read(db,True);missing=sorted(wanted-graph);declared=labels.get('spring-event')or set()
                results[name]=dict(natural_found=len(wanted&graph),labelled_found=len(wanted&declared),missing=missing)
            cases[mode]=results
    assert cases['literal']['previous']['natural_found']==4 and cases['literal']['current']['natural_found']==3,cases
    [miss]=cases['literal']['current']['missing'];assert miss[0][0:3]==('shop/OrderService.java','method','cancel') and miss[1]=='calls' and miss[2][0:3]==('shop/LegacyListener.java','method','onApplicationEvent'),miss
    assert cases['corrected']['current']['natural_found']==4 and cases['corrected']['current']['labelled_found']==4
    return dict(reference=f.PIN,previous_sha256=sha(old),candidate_sha256=sha(new),transport_sha256={str(x.relative_to(H.parents[1])):sha(x)for x in [F,producer,H/'evidence.py',Path(__file__).resolve()]},suite=sample['suite'],test=sample['test'],literal_files={k:hashlib.sha256(v.encode()).hexdigest()for k,v in sample['files'].items()},observed=cases,scope='Raw exact original endpoint/site/kind inclusion, plus separately corrected hierarchy. No exemption or whole-81-pass claim.')
if __name__=='__main__':
    up,old,new,out=map(lambda a:Path(a).resolve(),sys.argv[1:]);m=measure(up,old,new);out.write_text(json.dumps(m,indent=2)+'\n');print({k:v['current']for k,v in m['observed'].items()})
