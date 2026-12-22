#!/usr/bin/env python3
"""Measure upstream synthesized relationships against natural endpoint/type-equivalent edges in the Rust graph."""
import argparse,hashlib,json,os,sqlite3,subprocess,tempfile
from pathlib import Path
HERE=Path(__file__).resolve().parent
PIN="0be8aa41994daa80a3f2262bed4c6ff12dc4494b"
def read(path, rust):
    with sqlite3.connect(path.resolve().as_uri()+'?mode=ro',uri=True) as db:
        if rust:
            nr='SELECT id,path,kind,name,start_line,end_line FROM node'
            er='SELECT src,dst,kind,NULL FROM edge'
        else:
            nr='SELECT id,file_path,kind,name,start_line,end_line FROM nodes'
            er='SELECT source,target,kind,metadata FROM edges'
        nodes={r[0]:r[1:] for r in db.execute(nr)}
        graph=set();synth={}
        for src,dst,kind,meta in db.execute(er):
            if src not in nodes or dst not in nodes:continue
            edge=nodes[src],kind,nodes[dst]
            graph.add(edge)
            label=json.loads(meta or '{}').get('synthesizedBy')
            if label:synth.setdefault(label,set()).add(edge)
        if rust:
            # Relational adjacency is lean; evidence metadata lives in published file facts.
            for (file_json,) in db.execute("SELECT data FROM file"):
                for e in json.loads(file_json).get("edges",[]):
                    k=(e.get("metadata") or {}).get("synthesizedBy")
                    if k and e["source"] in nodes and e["target"] in nodes:
                        synth.setdefault(k,set()).add((nodes[e["source"]],e["kind"],nodes[e["target"]]))
        return graph,synth,set(nodes.values())
def main():
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('upstream',type=Path);p.add_argument('--binary',type=Path,required=True);p.add_argument('--output',type=Path,required=True);a=p.parse_args()
    up=a.upstream.resolve();b=a.binary.resolve()
    assert subprocess.check_output(['git','-C',up,'rev-parse','HEAD'],text=True).strip()==PIN
    inputs=json.loads(subprocess.check_output(['node',HERE/'original_fixtures.cjs',up]))
    cases=[]
    for case in inputs:
        with tempfile.TemporaryDirectory() as w:
            w=Path(w);home=w/'home';home.mkdir();root=w/'fixture';root.mkdir()
            for f,s in case['files'].items():dest=root/f;dest.parent.mkdir(exist_ok=True,parents=True);dest.write_text(s)
            env=dict(os.environ,HOME=str(home),XDG_CONFIG_HOME=str(home),SPANNERCG_NO_DAEMON='1',SPANNERCG_WORKERS='2',SPANNERCG_KERNEL='0')
            db=w/'rust.sqlite'
            row={k:case[k] for k in ('suite','test')};row['files']={k:hashlib.sha256(v.encode()).hexdigest()for k,v in case['files'].items()};cases.append(row)
            for name,cmd in [('rust',[b,'--db',db,'--repo','fixture','index',root]),('upstream',['node',up/'dist/bin/codegraph.js','index',root,'--quiet'])]:
                try:r=subprocess.run(cmd,capture_output=True,env=env,timeout=60)
                except subprocess.TimeoutExpired:row[name]='timeout';continue
                row[name]='indexed' if r.returncode==0 else f'index failed ({r.returncode})'
            if row['rust']!=row['upstream'] or row['upstream']!='indexed':continue
            up_graph,s,_=read(root/'.spannercg/spannercg.db',False);g,port_synth,n=read(db,True)
            relaxed=lambda e:(e[0][:3],e[1],e[2][:3]);rg={relaxed(e) for e in g};rn={q[:3] for q in n}
            row['port_labelled']={key:{'total':len(edges),'not_in_reference_graph':len(edges-up_graph),'one_extra':next(iter(sorted(edges-up_graph)),None)} for key,edges in sorted(port_synth.items())}
            row['observed']={name:{'reference':len(edges),'found_in_rust':len(edges & g),'found_ignoring_symbol_ranges':sum(relaxed(e) in rg for e in edges),'both_symbol_names_present':sum(e[0][:3] in rn and e[2][:3] in rn for e in edges),'one_missing':next(iter(sorted(edges-g)),None)}for name,edges in sorted(s.items())}
        print(row['suite'],row.get('observed',{}).keys(),flush=True)
    data={'upstream':PIN,'binary_sha256':hashlib.file_digest(b.open('rb'),'sha256').hexdigest(),'scope':'First it() per selected *-synthesizer and goframe test file with decodable top-level literal writes; no code or original test assertions executed. No hooks, loops, helper-generated or subsequent fixture stages evaluated. Only edges actually tagged synthesizedBy by original on these exact bytes enter denominator. Match both natural node endpoints (file/kind/name/start/end) plus edge kind; ignore original ID, metadata and column/edge site. This is coverage of a static fixture subset, not production precision or feature completeness.', 'cases':cases}
    a.output.write_text(json.dumps(data,indent=2)+'\n')
if __name__=='__main__':main()
