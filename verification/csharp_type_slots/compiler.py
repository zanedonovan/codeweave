"""Offline semantic verifier, supplied a local .NET 8 SDK. Indexed code is never executed."""
import argparse, hashlib, json, os, shutil, sqlite3, subprocess, tempfile
from pathlib import Path
HERE=Path(__file__).resolve().parent
def sha(p):
    with open(p,'rb') as f:return hashlib.file_digest(f,'sha256').hexdigest()
def measure(sdk,cli):
    exe=sdk/'dotnet';csc=next(sdk.glob('sdk/8.*/Roslyn/bincore/csc.dll'));roslyn=csc.parent
    refs=next(sdk.glob('packs/Microsoft.NETCore.App.Ref/8.*/ref/net8.0'))
    cases=[]
    with tempfile.TemporaryDirectory() as w:
        tmp=Path(w);p=tmp/'repo';p.mkdir(); out=tmp/'Inspect.dll'; db=tmp/'graph.sqlite'
        env={**os.environ,'DOTNET_NOLOGO':'1','DOTNET_CLI_HOME':str(tmp),'DOTNET_CLI_TELEMETRY_OPTOUT':'1','DOTNET_SKIP_FIRST_TIME_EXPERIENCE':'1'}
        env.setdefault('LLVM_PROFILE_FILE',str(tmp/'p-%p.profraw'))
        def call(cmd):return subprocess.check_output(cmd,text=True,env=env,cwd=tmp)
        call([exe,csc,'-nologo','-noconfig','-nostdlib','-langversion:12','-target:exe','-out:'+str(out),*['-r:'+str(x) for x in sorted(refs.glob('*.dll'))],*['-r:'+str(roslyn/x) for x in ('Microsoft.CodeAnalysis.dll','Microsoft.CodeAnalysis.CSharp.dll')],HERE/'Inspect.cs'])
        for x in ('Microsoft.CodeAnalysis.dll','Microsoft.CodeAnalysis.CSharp.dll'):shutil.copyfile(roslyn/x,tmp/x)
        (tmp/'Inspect.runtimeconfig.json').write_text(json.dumps({'runtimeOptions':{'tfm':'net8.0','framework':{'name':'Microsoft.NETCore.App','version':'8.0.0'}}}))
        def graph(*args):return json.loads(call([cli,'--db',db,'--repo','r','--json',*args]))
        def test(label,src,ok,errors,expected,assert_native):
            for old in p.glob('*.cs'):old.unlink()
            for f,s in src.items():(p/f).write_text(s)
            prob=json.loads(call([exe,out,refs,p]))
            assert prob['emitted']==ok and set(prob['diagnostics'])==set(errors),(label,prob)
            report=graph('sync' if cases else 'index',p)
            with sqlite3.connect(f'file:{db}?mode=ro',uri=True)as c:
                rows=list(c.execute("""select a.path,a.name,e.line,e.col,b.path,b.name,b.kind from edge e join node a on a.repo=e.repo and a.id=e.src join node b on b.repo=e.repo and b.id=e.dst where e.kind='references' order by 1,2,3,4,5,6"""))
            active={tuple(x)for x in rows if x[0] in ('Service.cs','OrderService.cs','Use.cs') and x[5] in {'SessionInfoDto','UserDto','IRepo','ICache','Box','IBox'}}
            kinds={'Record':'class','Class':'class','Interface':'interface','Struct':'struct'}
            cf={(r['source'],r['owner'],r['line'],r['column'],r['target'],r['name'],kinds.get(r['kind'],r['kind'])) for r in prob['slots'] if r['source'] in ('Service.cs','OrderService.cs','Use.cs') and r['name'] in {'SessionInfoDto','UserDto','IRepo','ICache','Box','IBox'}}
            assert len(cf)==expected,(label,cf)
            for source, owner, line, col, target, type_name, _ in active:
                for tool, term, path in [('callees',owner,source),('callers',type_name,target)]:
                    result=graph(tool,term,'--file',path,'--limit','100')
                    nodes={n['id']:(n['filePath'],n['name'])for n in [result['root'],*result['nodes']]}
                    assert any(e['kind']=='references' and e['line']==line and e['column']==col
                        and nodes.get(e['from']['id'])==(source,owner)
                        and nodes.get(e['to']['id'])==(target,type_name) for e in result['edges']), (label,tool,line,col,result)
            if assert_native: assert active==cf,(label,active,cf)
            else: assert not active,(label,active)
            cases.append({'case':label,'roslyn':prob,'native_slots':sorted(active),'identical_slot_sets':active==cf,'published':report['published'],'sources':{f:hashlib.sha256(s.encode()).hexdigest()for f,s in src.items()}})
        orig=json.loads((HERE.parents[1]/'crates/indexer/tests/fixtures/csharp-slots/original.json').read_text())
        test('literal-unresolved-attribute',orig,False,['CS0246'],9,True)
        corrected={**orig,'Attribute.cs':'namespace App; public sealed class FromKeyedServicesAttribute : System.Attribute { public FromKeyedServicesAttribute(string key){} }'}
        test('inert-attribute-declared',corrected,True,[],9,True)
        sources={'Defs.cs':'namespace N; public record Box(int X); public interface IBox<T> {}','Other.cs':'namespace Other; public class Box {}'}
        for label,body,ok,err,n,agree in [
            ('record-and-generic','namespace N; public class Host { public Box R()=>new Box(1); public IBox<int> P{get;} }',True,[],2,True),
            ('same-file-decoy-qualified','namespace N; public class Host { public Other.Box M()=>default; }',True,[],1,False),
            ('generic-shadow','namespace N; public class Host { public Box M<Box>()=>default; }',True,[],1,False),
            ('explicit-alias','using Alias=Other.Box; namespace N; public class Host { public Alias M()=>default; }',True,[],1,False),
            ('wrong-arity','namespace N; public class Host { public Box<int> M()=>default; }',False,['CS0308'],0,True),
            ('restored-record','namespace N; public class Host { public Box M()=>default; }',True,[],1,True),
        ]:test(label,{**sources,'Use.cs':body},ok,err,n,agree)
        global_alias={'Aliases.cs':'global using Box = Other.Box;','Other.cs':'namespace Other; public class Box {}'}
        test('global-alias-independent-scope',{**sources,**global_alias,'Use.cs':'namespace N; public class U { public Box M()=>default; }'},True,[],1,False)
        test('global-alias-conflicts-with-global-type',{**global_alias,'Defs.cs':'public class Box {}','Use.cs':'public class U { public Box M()=>default; }'},False,['CS0576'],0,True)
        return {'compiler':call([exe,csc,'-version']).strip(),'csc_sha256':sha(csc),'cli_sha256':sha(cli),'runner_sha256':sha(__file__),'roslyn_probe_sha256':sha(HERE/'Inspect.cs'),'scope':'C# 12 compilation to memory + source symbol coordinates vs public local archive, no fixture executed. Marked conservative abstentions are not counted as recovered source anchors.', 'cases':cases}
if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__)
    for key in ('sdk','cli','output'):p.add_argument(key,type=Path)
    opt=p.parse_args();r=measure(opt.sdk.resolve(),opt.cli.resolve());opt.output.write_text(json.dumps(r,indent=2)+'\n');print(r['compiler'],len(r['cases']),'compiler/archive controls passed')
