#!/usr/bin/env python3
"""The exact upstream source in one warm repo with different external settings."""
from contextlib import closing
import argparse,hashlib,json,shutil,sqlite3,subprocess,tempfile
from pathlib import Path
from compiler import get_source, PIN
HERE=Path(__file__).resolve().parent
def run(up,binary):
    full,src=get_source(up); digest=lambda b:hashlib.sha256(b).hexdigest()
    with tempfile.TemporaryDirectory()as tmp:
        base=Path(tmp);tree=base/'repo';tree.mkdir();db=base/'index.db';f=base/'codeweave';shutil.copy2(binary,f)
        def cli(*args):return json.loads(subprocess.check_output([f,'--db',db,'--repo','r',*args]))
        main=tree/'Main.scala';main.write_bytes(src.encode());settings=tree/'build.sbt';records=[]
        for label,setting,body,expected in [('no-setting',None,src,False),('scala3','3.3.8',src,True),('scala2','2.13.16',src,False),('removed',None,src,False),('case-class-scala2','2.13.16',src.replace('class Point(x: Int)','case class Point(x: Int)',1),True)]:
            if setting:settings.write_text(f'scalaVersion := "{setting}"\n')
            else:settings.unlink(missing_ok=True)
            main.write_bytes(body.encode());index=cli('index',tree);assert main.read_bytes()==body.encode()
            with closing(sqlite3.connect(f'file:{db}?mode=ro',uri=True)) as c:
                ns=[json.loads(row[0]) for row in c.execute("SELECT data FROM node WHERE repo='r'")];g=json.loads(c.execute("select data from file where repo='r' and path='Main.scala'").fetchone()[0])
            def incoming(q):
                n,=[n for n in ns if n['qualifiedName']==q and n['kind']=='method']
                res=cli('callers',n['id'],'--limit','40','--json')
                if res['truncated'] or res['root']['id']!=n['id']:raise ValueError('incomplete CLI caller result')
                byid={s['id']:s['name'] for s in ns}
                return sorted({byid[e['from']['id']] for e in res['edges']})
            obs=[incoming(x)for x in ('Point::dist','Other::dist')]
            if obs!=([['run'],[]] if expected else [[],[]]):raise ValueError(f'{label}: mismatch {obs}')
            edges=[e for e in g['edges'] if (e.get('metadata')or{}).get('basis')=='scala-local-declared-factory-result']
            if len(edges)!=int(expected):raise ValueError('wrong stored attribution')
            proven=[e['metadata'].get('scalaVersion')for e in edges]
            if proven!=(['3.3.8']if label=='scala3'else [None]if expected else []):raise ValueError('missing/misattributed dialect proof')
            records.append(dict(scenario=label,source_sha256=digest(main.read_bytes()),setting=setting,revision=index['revision'],point_callers=obs[0],other_callers=obs[1],recorded_scala_version=proven))
        if len(set(r['source_sha256']for r in records[:4]))!=1 or records[0]['revision']==records[1]['revision']:raise ValueError('not identical source or missing warm revision')
        return dict(upstream=PIN,source_line=4157,original_file_sha256=digest(full),binary_sha256=digest(f.read_bytes()),scope='Real CLI, index/read in a single warm repository; no sbt, compiler or source program execution in this probe.',scenarios=records)
if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('upstream',type=Path);p.add_argument('binary',type=Path);p.add_argument('out',type=Path);a=p.parse_args()
    o=run(a.upstream.resolve(),a.binary.resolve());a.out.write_text(json.dumps(o,indent=2)+'\n');print([(r['scenario'],r['point_callers']) for r in o['scenarios']])
