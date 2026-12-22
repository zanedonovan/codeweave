#!/usr/bin/env python3
"""Exercise actual indexed navigation separately from the isolated-fragment evidence."""
import argparse,hashlib,json,os,sqlite3,subprocess,tempfile
from pathlib import Path
HERE=Path(__file__).resolve().parent
FILES={
    "pages/package.json":'{"dependencies":{"astro":"^5.1.0"}}',
    "pages/src/pages/forecast/[city].astro":"<main>Forecast</main>\n",
    "pages/src/pages/news.xml.ts":"export function GET(){return new Response('news')}\n",
    "pages/src/pages/private.ts":"export default function GET(){return 2}\n",
    "sibling/package.json":'{"dependencies":{"astro":"npm:other@1"}}',
    "sibling/src/pages/forecast/[city].astro":"<main>Other</main>\n",
    "fragment.py":"@app.get('/unbound')\ndef candidate(): pass\n",
    "real.py":"from fastapi import APIRouter\nrouter=APIRouter()\n@router.get('/weather')\ndef report_weather(): pass\n",
    "conf/routes":"GET /commute controllers.Trip.options\n-> /outside externals.Other\n",
}
def run(exe):
    with tempfile.TemporaryDirectory() as w:
        w=Path(w);p=w/'project';db=w/'graph.db';home=w/'home';home.mkdir()
        def put(f,s):
            file=p/f;file.parent.mkdir(exist_ok=True,parents=True);file.write_text(s)
        for f,s in FILES.items():put(f,s)
        env=dict(os.environ,HOME=str(home),XDG_CONFIG_HOME=str(home))
        def cli(*a):return json.loads(subprocess.check_output([exe,'--repo','r','--db',db,*a],env=env))
        def paths(term):return sorted([n['name'],n['filePath']] for n in cli('query',term,'--kind','route','--limit','50')['nodes'])
        def grouped():
            return {k:paths(k) for k in ['forecast','news','unbound','weather','commute','private','outside']}
        cold=cli('index',p);initial=grouped()
        expected={'forecast':[['/forecast/:city','pages/src/pages/forecast/[city].astro']],'news':[['/news.xml','pages/src/pages/news.xml.ts']],
                  'weather':[['GET /weather','real.py']],'commute':[['GET /commute','conf/routes']],'unbound':[],'private':[],'outside':[]}
        assert initial==expected,(initial,expected)
        with sqlite3.connect(db.resolve().as_uri()+'?mode=ro',uri=True) as con:
            typed=con.execute("SELECT a.name,e.kind,b.name FROM edge e JOIN node a ON a.repo=e.repo AND a.id=e.src JOIN node b ON b.repo=e.repo AND b.id=e.dst WHERE a.kind='route' AND a.path='real.py' ORDER BY 1,2,3").fetchall()
            assert typed==[('GET /weather','references','report_weather')],typed
            metas=[json.loads(r[0])['metadata'] for r in con.execute("SELECT data FROM node WHERE kind='route' AND path LIKE 'pages/%'")]
            assert len(metas)==2 and all(m['scope']=='defaultFileConvention' and m['packageManifest']=='pages/package.json' and m['registrationVerified'] is False for m in metas),metas
        warm=cli('index',p)
        assert warm['revision']==cold['revision'] and grouped()==expected
        put('pages/package.json','{"dependencies":{}}')
        modified=cli('index',p);post=grouped()
        assert modified['revision']!=cold['revision'] and post=={**expected,'news':[],'forecast':[]}
        return {'binary_sha256':hashlib.sha256(exe.read_bytes()).hexdigest(),'source_sha256':hashlib.sha256(Path(__file__).read_bytes()).hexdigest(),'files_sha256':{k:hashlib.sha256(v.encode()).hexdigest() for k,v in FILES.items()},'scope':'Actual index/query on local fixture; SQL used only for typed internal evidence and declaration-level metadata. No runtime framework invoked.','cold':initial,'warm_same_revision':True,'package_removed':post,'typed':typed,'astro_metadata':metas}
if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('binary',type=Path);p.add_argument('out',type=Path);a=p.parse_args()
    a.out.write_text(json.dumps(run(a.binary.resolve()),indent=2,ensure_ascii=False)+'\n');print('Cold/warm/manifest-only project route controls passed')
