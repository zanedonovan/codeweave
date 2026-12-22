#!/usr/bin/env python3
"""Check the exact #4157 source against two explicit compilers without executing it."""
import argparse, hashlib, json, os, re, subprocess, tempfile
from pathlib import Path
HERE=Path(__file__).resolve().parent
PIN="0be8aa41994daa80a3f2262bed4c6ff12dc4494b"
def sha(b):return hashlib.sha256(b).hexdigest()
def get_source(u):
    raw=subprocess.check_output(["git","-C",u,"cat-file","blob",PIN+":__tests__/resolution.test.ts"])
    lines=raw.decode().splitlines(keepends=True)
    region="".join(lines[4156:4174])
    if not region.startswith("    it('resolves a case-class apply construction Point(x).dist()"):raise ValueError("unrecognized pinned fixture")
    hits=re.findall(r"`([^$\x60]*class Point\(x: Int\)[^$\x60]*)`",region)
    if len(hits)!=1 or not hits[0].startswith("class Point") or hits[0].count("Point(3).dist()")!=1: raise ValueError("could not uniquely identify original literal")
    return raw,hits[0]
def measure(up,jars):
    raw,src=get_source(up)
    locked=json.loads((HERE/"compiler-jars.json").read_text())
    for item in locked:
        if sha((jars/item["file"]).read_bytes())!=item["sha256"]:raise ValueError("jar digest mismatch: "+item["file"])
    env={**os.environ,"LC_ALL":"C","JAVA_TOOL_OPTIONS":"","_JAVA_OPTIONS":"","JDK_JAVA_OPTIONS":""}
    findings=[]
    with tempfile.TemporaryDirectory() as work:
        root=Path(work);env["HOME"]=str(root)
        for version in ("2.13.16","3.3.8"):
            subset=[jars/i["file"] for i in locked if i["file"].endswith("-2.13.16.jar")==version.startswith("2.")]
            cp=os.pathsep.join(map(str,subset))
            for variant,code in (("original",src),("case-control",src.replace("class Point(x: Int)","case class Point(x: Int)",1))):
                dst=root/(variant+version);dst.mkdir();f=dst/"Main.scala";f.write_text(code)
                compiler="scala.tools.nsc.Main" if version.startswith("2.") else "dotty.tools.dotc.Main"
                cmd=["java","-Xmx320m","-Duser.home="+str(root),"-cp",cp,compiler,"-classpath",cp,"-d",str(dst),str(f)]
                p=subprocess.run(cmd,capture_output=True,env=env,timeout=60)
                diag=re.sub(r'\x1b\[[0-9;]*m','',(p.stdout+p.stderr).decode())
                fail=version=="2.13.16" and variant=="original"
                if fail:
                    if p.returncode!=1 or "not found: value Point" not in diag or 'Point(3).dist()' not in diag:raise ValueError("unrecognized rejection: "+diag[-1800:])
                    why="not found: value Point"
                else:
                    if p.returncode!=0 or not all((dst/(c+".class")).exists() for c in ("Main$","Point","Other")):raise ValueError("compiler failed: "+diag[-1800:])
                    why="compiler emitted Main$, Point and Other class files"
                findings.append({"scala":version,"fixture":variant,"fixture_sha256":sha(code.encode()),"compiled":not fail,"observation":why})
    return {"upstream":PIN,"resolution_test_sha256":sha(raw),"scala3_rules":"https://docs.scala-lang.org/scala3/reference/other-new-features/creator-applications.html","source_line":4157,
            "jar_manifest_sha256":sha((HERE/"compiler-jars.json").read_bytes()),
            "scope":"Compiler acceptance witnesses on an unchanged upstream literal plus a one-keyword case-class control; no JVM code executed from the fixture. The original does not specify a Scala dialect.","outcomes":findings}
if __name__=="__main__":
    p=argparse.ArgumentParser(description=__doc__);p.add_argument("upstream",type=Path);p.add_argument("verified_jar_directory",type=Path);p.add_argument("output",type=Path);a=p.parse_args()
    o=measure(a.upstream.resolve(),a.verified_jar_directory.resolve());a.output.write_text(json.dumps(o,indent=2)+"\n")
    for x in o['outcomes']: print(x['scala'],x['fixture'],x['compiled'],x['observation'])
