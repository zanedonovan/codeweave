#!/usr/bin/env python3
"""Compare archive-visible source evidence after cold, warm, edited and fresh indexes."""
import argparse, hashlib, json, sqlite3, subprocess, tempfile
from pathlib import Path
DS='lib/service.dart'; DT='lib/models.dart'; RS='lib/init.rb'; RT='lib/app/worker.rb'; PS='forms/Panel.pas'; PT='forms/Panel.dfm'
DART="""/* 🧭 */ import 'models.dart';
class UserService extends Repository with Loggable {
  /* 🧭 */ User get() => User();
}
"""
TYPES="class User {}\nmixin Loggable {}\nclass Repository {}\n"
RUBY="  require_relative 'app/worker'\n"
PASCAL="""unit Panel;
interface
type TPanel = class
end;
implementation
{$R *.dfm}
end.
"""
FORM="object Panel: TPanel\nend\n"
def sha(p):return hashlib.sha256(p.read_bytes()).hexdigest()
def u16prefix(s,t):return len(s[:s.index(t)].encode('utf-16-le'))//2
def varint(n):
    b=bytearray()
    while n>=128:b.append((n%128)+128);n//=128
    return bytes(b)+bytes([n])
def fld(n,b):return varint((n<<3)|2)+varint(len(b))+b
def run(cli,legacy):
 with tempfile.TemporaryDirectory() as work:
    w=Path(work);root=w/'src';root.mkdir();db=w/'warm.db';receipts={}
    def write(path,value):
        f=root/path;f.parent.mkdir(parents=True,exist_ok=True)
        if value is None:f.unlink()
        else:f.write_bytes(value.replace('\n','\r\n').encode())
    def snap(db,op,*extra):
        r=subprocess.run([cli,'--db',db,'--repo','proof',op,root,'--json',*extra],capture_output=True,timeout=35)
        assert not r.returncode,r.stderr
        res=json.loads(r.stdout)
        with sqlite3.connect(f'file:{db}?mode=ro',uri=True)as c:
            assert not c.execute('SELECT 1 FROM file WHERE source IS NOT NULL').fetchone()
            rows=[json.loads(d)for d, in c.execute('select data from file order by path')]
        ns={n['id']:(f['path'],n['kind'],n['name'])for f in rows for n in f['nodes']}
        edges=sorted((ns[e['source']],ns[e['target']],e['kind'],e.get('line')or 0,e.get('column')or 0,json.dumps(e.get('metadata'),sort_keys=True))for f in rows for e in f['edges'])
        return edges,res['revision']
    def check(label,op='sync'):
        out,revision=snap(db,op)
        with tempfile.TemporaryDirectory(dir=w)as fresh:assert snap(Path(fresh)/'archive','index')[0]==out,label
        receipts[label]=hashlib.sha256(json.dumps(out).encode()).hexdigest()
        return out,revision
    def select(data,source,kind):
        return [(b[0],b[2],edge,l,c)for a,b,edge,l,c,m in data if a[0]==source and json.loads(m or 'null') and json.loads(m).get('basis')==kind]
    def file_edges(data,source,target,expected):
        vals=[(b[0],l,c)for a,b,k,l,c,m in data if a[0]==source and a[1]=='file' and b[1]=='file' and k in ('imports','references') and b[0].endswith(target)]
        assert vals==expected,(source,target,vals,expected)
    def typed(data):
        return select(data,DS,'dart-imported-declaration')
    def semantic_types(data):
        return [(b[0],b[2],edge,l,c)for a,b,edge,l,c,_ in data if a[0]==DS and b[0]!=DS and b[2] in ('User','Repository','Loggable') and edge in ('references','implements','extends')]
    for p,v in [(DS,DART),(DT,TYPES),('other/models.dart',TYPES),(RS,RUBY),(RT,'module Target\nend\n'),('other/worker.rb','module Decoy\nend\n'),(PS,PASCAL),(PT,FORM),('other/Panel.dfm',FORM)]:write(p,v)
    initial,rev=check('positive','index'); assert check('noop')==(initial,rev)
    dsite=u16prefix(DART.splitlines()[0],'import')
    file_edges(initial,DS,'models.dart',[] if legacy else[(DT,1,dsite)])
    file_edges(initial,RS,'worker.rb',[] if legacy else[(RT,1,2)])
    file_edges(initial,PS,'Panel.dfm',[] if legacy else[(PT,6,0)])
    positives=typed(initial)
    if legacy:assert not positives
    else:
        expected={(DT,'Repository','extends',2,u16prefix(DART.splitlines()[1],'Repository')),(DT,'Loggable','implements',2,u16prefix(DART.splitlines()[1],'Loggable')),(DT,'User','references',3,u16prefix(DART.splitlines()[2],'User'))}
        assert set(positives)==expected,(positives,expected)
        assert set(semantic_types(initial))==expected
    for label,body in [('foreign_receiver',"self.require_relative 'app/worker'\n"),('load_path',"require 'app/worker'\n"),('interpolation','require_relative "app/#{worker}"\n'),('expression',"require_relative('app/' + 'worker')\n"),('escape',"require_relative '../../other/worker'\n")]:
        write(RS,body);edges,_=check('ruby_'+label);file_edges(edges,RS,'worker.rb',[])
    write(RS,RUBY);write('override.rb','def require_relative(x)\nend\n');edges,_=check('ruby_project_method_shadow');file_edges(edges,RS,'worker.rb',[])
    for keyword,source in [('alias','alias require_relative something_else'),('undef','undef :require_relative')]:
        write('override.rb',source+'\n');edges,_=check('ruby_'+keyword);file_edges(edges,RS,'worker.rb',[])
    write('override.rb',None);assert check('ruby_restored')==(initial,rev)
    for label,suffix in [('show',' show User'),('hide',' hide User'),('prefix',' as model'),('conditional'," if (dart.library.io) 'models.dart'")]:
        write(DS,DART.replace("'models.dart';", "'models.dart'"+suffix+';'));edges,_=check('dart_'+label);assert not typed(edges) and not semantic_types(edges),label
    write('lib/duplicate.dart',TYPES);write(DS,"import 'duplicate.dart';\n"+DART);edges,_=check('dart_competing_import');assert not typed(edges) and not semantic_types(edges)
    write('lib/duplicate.dart',None)
    write(DS,DART.replace('UserService extends','UserService<User> extends'));edges,_=check('dart_type_parameter');assert all(v[1]!='User' for v in semantic_types(edges)),semantic_types(edges)
    write(DS,DART.replace('*/ User get','*/ foreign.User get'));edges,_=check('dart_foreign_qualified');assert all(v[1]!='User'for v in semantic_types(edges)),semantic_types(edges)
    write(DS,DART);write(DT,None);edges,_=check('dart_missing_exact_file');assert not typed(edges);file_edges(edges,DS,'models.dart',[])
    write(DT,TYPES);assert check('dart_restored')==(initial,rev)
    for label,body in [('unit_name',PASCAL.replace('unit Panel','unit Unrelated')),('comment',PASCAL.replace('{$R *.dfm}','{ not a real resource: $R *.dfm }')),('conditional',PASCAL.replace('{$R *.dfm}','{$IFDEF ENABLED}\n{$R *.dfm}\n{$ENDIF}'))]:
        write(PS,body);edges,_=check('pascal_'+label);file_edges(edges,PS,'Panel.dfm',[])
    write(PS,PASCAL);write(PT,None);edges,_=check('pascal_missing_sibling');file_edges(edges,PS,'Panel.dfm',[])
    write(PT,FORM);assert check('pascal_restored')==(initial,rev)
    for path in [DS,DT,RS,RT,PS,PT]:
        scip=w/'ownership.scip';scip.write_bytes(fld(2,fld(1,path.encode())+fld(5,(root/path).read_bytes())+b'\x30\x01'))
        with tempfile.TemporaryDirectory(dir=w)as found:edges,_=snap(Path(found)/'scip.db','index','--scip',scip)
        if path in [DS,DT]:assert not typed(edges) and not semantic_types(edges);file_edges(edges,DS,'models.dart',[])
        elif path in [RS,RT]:file_edges(edges,RS,'worker.rb',[])
        else:file_edges(edges,PS,'Panel.dfm',[])
    return dict(binary_sha256=sha(cli),verifier_sha256=sha(Path(__file__)),legacy=legacy,typed_uses=positives,explicit_file_import_utf16_columns=[dsite,2,0],warm_equals_fresh_by_scenario=receipts,scip_both_ends=[DS,DT,RS,RT,PS,PT],source_retained=False,runtime_executed=False)
if __name__=='__main__':
    a=argparse.ArgumentParser();a.add_argument('cli',type=Path);a.add_argument('out',type=Path);a.add_argument('--legacy',action='store_true');p=a.parse_args();p.out.write_text(json.dumps(run(p.cli.resolve(),p.legacy),indent=2)+'\n')
