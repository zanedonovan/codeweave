#!/usr/bin/env python3
"""Authored source-only cold/warm/edit/rollback CLI and persisted SQLite checks."""
import argparse,hashlib,json,sqlite3,subprocess,tempfile
from pathlib import Path
C='#define ATTR __attribute__((unused))\ntypedef int COUNT;\nATTR COUNT* item(void) { return 0; }\n'
CPP='#define ENGINE_API\nclass FOO final { public: int value; };\nstruct Base {}; struct BAR final : Base {};\nclass ENGINE_API Public final {};\n'
def verify(exe):
 sha=lambda b:hashlib.sha256(b).hexdigest()
 with tempfile.TemporaryDirectory() as w:
    base=Path(w);src=base/'src';src.mkdir();db=base/'index.sqlite';(src/'a.c').write_text(C);cpp=src/'b.hpp';cpp.write_text(CPP)
    common=[exe,'--repo','cfamily','--db',db,'--json'];rows=[]
    for phase in ('cold','identical','rename','broken'):
      if phase=='rename':cpp.write_text(CPP.replace('Public','Renamed'))
      if phase=='broken':cpp.write_text('class BROKEN { int nope( ; };\n')
      res=subprocess.run([*common,'index'if phase=='cold'else 'sync',src],capture_output=True,timeout=30)
      with sqlite3.connect(f'file:{db}?mode=ro',uri=True)as c:
       revision,=c.execute('select revision from repo where id=?',('cfamily',)).fetchone()
       node=lambda name:c.execute('select id,kind,start_line from node where repo=? and name=?',('cfamily',name)).fetchall()
       if phase=='broken':assert res.returncode!=0 and revision==rows[-1]['revision'] and not node('BROKEN');rows.append(dict(phase=phase,rollback_to=revision));continue
       assert res.returncode==0,res.stderr;r=json.loads(res.stdout)
       assert r['files']==2 and r['reused']=={'cold':0,'identical':2,'rename':1}[phase]
       for name in ('FOO','BAR','Public' if phase!='rename' else 'Renamed'):assert node(name) and node(name)[0][1] in ('class','struct'),(name,node(name))
       assert len(node('item'))==1 and node('item')[0][1:] == ('function',3)
       if phase=='rename':assert not node('Public')
       assert not c.execute('select 1 from file where source is not null').fetchone()
       got=subprocess.check_output([*common,'node',node('item')[0][0]],timeout=12);assert node('item')[0][0] in got.decode()
       rows.append(dict(phase=phase,revision=revision,reused=r['reused'],extracted=r['extracted'],read_item=True,present_named_final_types=['FOO','BAR','Public' if phase!='rename' else 'Renamed'],source_stored=False))
 return dict(scope='authored local real CLI/SQLite observations, independent of 46 upstream tests',cli_sha256=sha(exe.read_bytes()),runner_sha256=sha(Path(__file__).read_bytes()),fixtures={n:sha(s.encode())for n,s in [('a.c',C),('b.hpp',CPP)]},states=rows)
if __name__=='__main__':
 p=argparse.ArgumentParser(description=__doc__);p.add_argument('exe',type=Path);p.add_argument('output',type=Path);a=p.parse_args();d=verify(a.exe.resolve());a.output.write_text(json.dumps(d,indent=2)+'\n');print('4 real publish/cache/rollback states')
