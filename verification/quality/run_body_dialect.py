"""Replay the literal and corrected dialect on the candidate. No build script or fixture program is executed."""
import argparse,json,os,re,sqlite3,sys,tempfile
from pathlib import Path
from contextlib import closing
import body_dialect as D
from whole_body import HERE,PIN,digest,need,sha
from run_body_controls import links,load_tool

def replay(up,cli,jars):
    need(jars and jars.is_dir(),"the verified Scala compiler JAR directory (--scala-jars) is required")
    before=digest(cli);compiler=load_tool(D.TOOL/"compiler.py");raw,body=compiler.get_source(up)
    need(sha(raw)==D.SUITE and sha(body.encode())==D.SRC and digest(D.TOOL/"compiler-jars.json")==D.JARS,"Scala source policy changed")
    fixed=body.replace("class Point(x: Int)","case class Point(x: Int)",1)
    need(sha(fixed.encode())==D.CASE,"wrong case-class control")
    check=compiler.measure(up,jars);rows=[]
    with tempfile.TemporaryDirectory() as work:
        ws=Path(work);d=ws/"src";d.mkdir();src=d/"Main.scala";setting=d/"build.sbt";home=ws/"home";home.mkdir()
        env=dict(os.environ,HOME=str(home),XDG_CONFIG_HOME=str(home),LLVM_PROFILE_FILE=str(ws/"%p.profraw"))
        for i,(name,metadata,source,_) in enumerate(D.SCENARIOS):
            src.write_bytes((body if source==D.SRC else fixed).encode())
            if metadata is None:setting.unlink(missing_ok=True)
            else:setting.write_bytes(metadata.encode())
            measured=links(cli,src,ws,env,{"source":D.OWNER,"targets":D.TARGETS},"sync" if i else "index")
            with closing(sqlite3.connect((ws/"graph.sqlite").resolve().as_uri()+'?mode=ro',uri=True)) as db:
                graph=json.loads(db.execute("SELECT data FROM file WHERE repo='controlled' AND path='Main.scala'").fetchone()[0])
            bases=[{k:m.get(k) for k in ("basis","scalaVersion","sourceSetting")} for e in graph["edges"]
                   if (m:=e.get("metadata") or {}).get("basis")=="scala-local-declared-factory-result"]
            rows.append(dict(scenario=name,source_sha256=digest(src),setting_sha256=digest(setting) if setting.exists() else None,links=measured,stored_basis=bases))
    res=load_tool(HERE.parent/"resolution_bodies/run.py");full=raw.decode()
    head,tail=full.split("`"+body+"`",1)
    needle="      cg = await CodeGraph.init(tempDir, { index: true });"
    need(full.count("`"+body+"`")==1 and tail.split(needle,1)[0].strip()==");" and "expect(await callerNamesOf('Point::dist'))" in tail.split(needle,1)[1][:120],"not uniquely bound to #4157 fixture setup")
    results={}
    for name,value,src in (("scala3",D.S3,body),("case-class-scala2",D.S2,fixed)):
        insertion="      fs.writeFileSync(path.join(tempDir, 'build.sbt'), "+json.dumps(value)+");\n"
        suite=head+"`"+src+"`"+tail.replace(needle,insertion+needle,1)
        with tempfile.TemporaryDirectory() as work:
            one=res.portable.lane(Path(work),up,cli,True,{"resolution":suite.encode()},require_assertions=True,pattern="^"+re.escape(D.TITLE)+"$",
                expected_count=1,adapter_path=HERE.parent/"resolution_bodies/adapter.mjs",alias_names=res.ALIASES)
        results[name]=one[("resolution.test.ts",D.TITLE)]
    need(digest(cli)==before,"Scala CLI changed while measuring")
    return dict(upstream=PIN,cli_sha256=before,suite_sha256=sha(raw),compiler=check,warm=rows,corrected_bodies=results)
if __name__=="__main__":
    q=argparse.ArgumentParser(description=__doc__);q.add_argument("upstream",type=Path);q.add_argument("cli",type=Path);q.add_argument("jars",type=Path);q.add_argument("out",type=Path);a=q.parse_args()
    a.out.write_text(json.dumps(replay(a.upstream.resolve(),a.cli.resolve(),a.jars.resolve()),indent=2)+"\n")
