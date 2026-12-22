#!/usr/bin/env python3
"""Actual offline library compilation; invalid source must fail for member access, never missing Main."""
import argparse,hashlib,json,os,re,subprocess,tempfile
from pathlib import Path
HERE=Path(__file__).parent.resolve()
FIX=HERE.parents[1]/"crates/indexer/tests/fixtures/nominal_chains"
def compile_sources(command,env):
    version=subprocess.check_output([*command,"--version"],env=env,text=True).strip()
    rows={}
    with tempfile.TemporaryDirectory() as w:
        tmp=Path(w)
        for k,factory,member,am in [("create","Create()","Bar()","public"),("config","Make(Config)","Build()","internal")]:
            raw=(FIX/f"csharp-{k}.cs").read_text()
            corrected=(FIX/f"csharp-{k}-accessible.cs").read_text()
            for variant,src,expected in [("literal",raw,factory),("member_accessible_only",corrected.replace(am+" static Foo","static Foo"),factory),
                                         ("factory_accessible_only",corrected.replace(am+" void","void"),member),("repaired",corrected,None)]:
                (tmp/"Main.cs").write_text(src)
                out=tmp/(k+"-"+variant+".dll")
                p=subprocess.run([*command,"-target:library","-out:"+str(out),str(tmp/"Main.cs")],env=env,capture_output=True,text=True,cwd=tmp)
                diagnostics=[l.replace(str(tmp)+"/","") for l in (p.stderr+"\n"+p.stdout).splitlines() if ": error " in l]
                if expected:
                    assert p.returncode!=0 and not out.exists() and len(diagnostics)==1,(k,variant,p.stdout,p.stderr)
                    assert "error CS0122:" in diagnostics[0] and "Foo."+expected in diagnostics[0],diagnostics
                else:
                    assert p.returncode==0 and diagnostics==[] and out.stat().st_size>0,(p.returncode,diagnostics,p.stderr)
                rows[k+"-"+variant]={"sha256":hashlib.sha256(src.encode()).hexdigest(),"exit":p.returncode,"target":"library","diagnostics":diagnostics}
    return {"scope":"Mono C# library compiler diagnostics on exact upstream and independently isolated factory/member access gates. These are compiler results, not graph output or observed CLR dispatch.","compiler":version,"cases":rows}
def main():
    p=argparse.ArgumentParser(description=__doc__);p.add_argument("--mono-root",type=Path,help="optional extracted unmodified Mono installation");p.add_argument("--output",type=Path,required=True);a=p.parse_args()
    env=dict(os.environ);command=["mcs"]
    if a.mono_root:
        r=a.mono_root.resolve();b=r/"usr/lib/mono/4.5"
        env.update(MONO_PATH=str(b),MONO_CFG_DIR=str(r/"etc"),LD_LIBRARY_PATH=str(r/"usr/lib"))
        command=[str(r/"usr/bin/mono-sgen"),"--config",str(r/"etc/mono/config"),str(b/"mcs.exe"),"-noconfig","-nostdlib","-r:"+str(b/"mscorlib.dll")]
    a.output.write_text(json.dumps(compile_sources(command,env),indent=2)+"\n")
if __name__=="__main__":main()
