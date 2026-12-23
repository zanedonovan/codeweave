"""Compile one generated, inert Razor SDK project; inspect IL TypeDefs, never run it."""
from pathlib import Path
import hashlib,json,os,re,subprocess,sys,tempfile
H=Path(__file__).resolve().parent
def sha(f):
    with open(f,'rb')as r:return hashlib.file_digest(r,'sha256').hexdigest()
PROJECT='''<Project Sdk="Microsoft.NET.Sdk.Razor"><PropertyGroup><TargetFramework>net8.0</TargetFramework><RootNamespace>Actual</RootNamespace><EmitCompilerGeneratedFiles>true</EmitCompilerGeneratedFiles></PropertyGroup><ItemGroup><FrameworkReference Include="Microsoft.AspNetCore.App" /></ItemGroup></Project>'''
PAGE='<h1>List</h1>\n@code {\n  private CatalogBrand _b = new CatalogBrand();\n}\n'
def cert(sdk):
    exe=sdk/'dotnet';csc=next(sdk.glob('sdk/8.*/Roslyn/bincore/csc.dll'));refs=next(sdk.glob('packs/Microsoft.NETCore.App.Ref/8.*/ref/net8.0'));razor=next(sdk.glob('sdk/8.*/Sdks/Microsoft.NET.Sdk.Razor/source-generators/Microsoft.CodeAnalysis.Razor.Compiler.dll'))
    with tempfile.TemporaryDirectory()as d:
        q=Path(d);p=q/'fixture';p.mkdir();(p/'Pages').mkdir();(p/'Demo.csproj').write_text(PROJECT)
        (q/'NuGet.Config').write_text('<configuration><packageSources><clear /></packageSources></configuration>')
        (p/'Pages/List.razor').write_text(PAGE)
        a=p/'Entities.cs';a.write_text('namespace App.Entities { public class CatalogBrand {} }')
        b=p/'Models.cs';b.write_text('namespace App.Models { public class CatalogBrand {} }')
        env={**os.environ,'DOTNET_NOLOGO':'1','DOTNET_CLI_HOME':d,'DOTNET_CLI_TELEMETRY_OPTOUT':'1','DOTNET_SKIP_FIRST_TIME_EXPERIENCE':'1','DOTNET_CLI_WORKLOAD_UPDATE_NOTIFY_DISABLE':'1','MSBUILDDISABLENODEREUSE':'1','NUGET_PACKAGES':str(q/'packages'),'DOTNET_ROOT':str(sdk)}
        def cmd(*args,check=True):
            r=subprocess.run([exe,*map(str,args)],env=env,cwd=p,timeout=90,stdout=subprocess.PIPE,stderr=subprocess.STDOUT,text=True)
            if check and r.returncode:raise RuntimeError(r.stdout[-2000:])
            return r
        probe=q/'Inspect.dll';cmd(csc,'-nologo','-noconfig','-nostdlib','-langversion:12','-target:exe','-out:'+str(probe),*['-r:'+str(i) for i in sorted(refs.glob('*.dll'))],H/'Inspect.cs')
        probe.with_suffix('.runtimeconfig.json').write_text(json.dumps({'runtimeOptions':{'tfm':'net8.0','framework':{'name':'Microsoft.NETCore.App','version':'8.0.0'}}}))
        cmd('restore','Demo.csproj','--configfile',q/'NuGet.Config','--verbosity','quiet')
        rows=[];imp=p/'Pages/_Imports.razor';shadow=p/'Shadow.cs'
        for label,lines,extra,target,error in [
            ('dto','@using App.Models','', 'App.Models.CatalogBrand',None),
            ('renamed-import','@using App.Entities','', 'App.Entities.CatalogBrand',None),
            ('no-import','', '',None,'CS0246'),
            ('competing-import','@using App.Entities\n@using App.Models','',None,'CS0104'),
            ('same-generated-namespace-shadows','@using App.Models','namespace Actual.Pages { public class CatalogBrand {} }','Actual.Pages.CatalogBrand',None),
            ('restore','@using App.Models','','App.Models.CatalogBrand',None),
        ]:
            imp.write_text(lines+'\n');shadow.write_text(extra)
            r=cmd('build','Demo.csproj','--no-restore','-p:UseSharedCompilation=false','-nodeReuse:false','-v:quiet',check=False)
            diag=sorted(set(re.findall(r': error ([A-Z]+[0-9]+):',r.stdout)));assert (r.returncode==0)==(target is not None) and (not diag if error is None else error in diag),(label,diag,r.stdout)
            emitted=json.loads(cmd(probe,p/'bin/Debug/net8.0/Demo.dll').stdout) if target else None
            if target:assert emitted=={'field':'_b','page':'Actual.Pages.List','target':target},(label,emitted)
            rows.append(dict(case=label,imports=lines,additional_source=extra,field_metadata=emitted,compiler_errors=diag))
        sources=list(p.glob('obj/Debug/net8.0/generated/**/*List*razor*.cs'))
        assert len(sources)==1 and '_b = new CatalogBrand()' in sources[0].read_text(),sources
        # Class presence alone cannot turn an ordinary tag into an actual component.
        (p/'Pages/List.razor').write_text('@using App\n<ToastComponent />\n')
        toast=p/'Toast.cs';toast.write_text('namespace App { public class ToastComponent {} }')
        def rebuild():return cmd('build','Demo.csproj','--no-restore','-p:UseSharedCompilation=false','-nodeReuse:false','-v:quiet',check=False)
        plain=rebuild();assert plain.returncode==0 and 'RZ10012' in plain.stdout and 'OpenComponent<' not in sources[0].read_text(),plain.stdout
        toast.write_text('namespace App { public class ToastComponent : Microsoft.AspNetCore.Components.ComponentBase {} }')
        component=rebuild();assert component.returncode==0 and 'OpenComponent<global::App.ToastComponent>' in sources[0].read_text(),sources[0].read_text()
        # Unchanged #6155 uses object as its receiver: an extension declaration
        # on object does not invent an object's missing Services property.
        ext=p/'Extension.cs';ext.write_text('namespace App { public static class Ext { public static object AddCoreServices(this object services,int x){ return services; }} }')
        prog=p/'Program.cs';prog.write_text('namespace App { public class Program { public void Run(object builder){ builder.Services.AddCoreServices(1); } } }')
        bad=rebuild();assert bad.returncode!=0 and 'CS1061' in bad.stdout,bad.stdout
        prog.write_text('namespace App { public class Builder { public object Services => this; } public class Program {public void Run(Builder builder){builder.Services.AddCoreServices(1);} } }')
        fixed=rebuild();assert fixed.returncode==0,fixed.stdout
        return dict(dotnet_sdk=cmd('--version').stdout.strip(),razor_generator_sha256=sha(razor),csc_sha256=sha(csc),probe_sha256=sha(H/'Inspect.cs'),driver_sha256=sha(__file__),project_sha256=hashlib.sha256(PROJECT.encode()).hexdigest(),page_sha256=hashlib.sha256(PAGE.encode()).hexdigest(),component_tag={"plain_class":"RZ10012-no-OpenComponent","derived_class":"OpenComponent<global::App.ToastComponent>"},extension={"literal":"CS1061","declared_receiver":"accepted"},cases=rows)
if __name__=='__main__':
    root,out=map(lambda x:Path(x).resolve(),sys.argv[1:]);v=cert(root);out.write_text(json.dumps(v,indent=2)+'\n');print(v['dotnet_sdk'],len(v['cases']),'SDK controls')
