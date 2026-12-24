"""Read real CLI/SQLite/local SDK publications. Only fixture XML; no SQL execution."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import sqlite3
import subprocess
import tempfile

from compiler import HERE, PIN, SOURCE_SHA, exact_account, digest

MAP="<sqlMap namespace='Account'>\r\n<sql id='cols'>PRIVATE_FIXTURE_COLS</sql>\r\n<select id='get'>🚀 <include refid='cols'/></select></sqlMap>"
MODERN="<mapper namespace='demo.Ops'><sql id='cols'>PRIVATE_FIXTURE_COLS</sql><select id='get'><include refid='cols'/>"
BARE="<sqlMap><sql id='cols'>c</sql><select id='get'><include refid='cols'/></select></sqlMap>"

def sha_bytes(b):
    return hashlib.sha256(b).hexdigest()

def scip(path,source):
    def vi(n):
        b=bytearray()
        while n>=128:b.append((n&127)|128);n>>=7
        b.append(n);return b
    def fld(k,v):return vi(k*8+2)+vi(len(v))+v
    return fld(2,fld(1,path.encode())+fld(5,source.encode())+vi(6*8)+vi(1))

def cases(original):
    out={}
    original={f'src/main/resources/sqlmaps/{p}':s for p,s in original.items()}
    account='src/main/resources/sqlmaps/Account.xml'
    def add(label,files,owner='a.xml',want=False,legacy=True,old_target=None):
        out[label]=dict(files=files,owner=owner,want=want,legacy=legacy,old_target=old_target)
    add('original',original,account,True)
    add('local',{'a.xml':MAP},want=True)
    for name,q,want in [
        ('other-short',"<sqlMap namespace='Other'><sql id='cols'>c</sql></sqlMap>",False),
        ('global-short',"<sqlMap><sql id='cols'>c</sql></sqlMap>",False),
        ('qualified-collision',"<sqlMap namespace='Other'><sql id='Account.cols'>c</sql></sqlMap>",False),
        ('unknown-key',"<sqlMap namespace='Other'><sql id='${x}'>opaque</sql></sqlMap>",False),
        ('malformed-peer',"<sqlMap namespace='Other' <sql id='cols'>bad</sql></sqlMap>",False),
        ('unclosed-peer',"<sqlMap namespace='Other'><sql id='cols'>c</sql><!-- unclosed",False),
        ('unrelated-key',"<sqlMap namespace='Other'><sql id='different'>c</sql></sqlMap>",True),
        ('modern-decoy',"<mapper namespace='Account'><sql id='cols'>modern</sql></mapper>",True),
        ('config-decoy',"<sqlMapConfig><sqlMap resource='x.xml'/></sqlMapConfig>",True),
        ('cdata-decoy',"<mapper namespace='Other'><sql id='x'><![CDATA[<sqlMap>]]></sql></mapper>",True),
    ]: add(name,{'a.xml':MAP,'b.xml':q},want=want)
    add('local-restore',{'a.xml':MAP},want=True)
    for name,src,want,old_target in [
        ('bare-valid',BARE,True,'cols'),
        ('bare-late',"<sqlMap><select id='get'><include refid='cols'/></select><sql id='cols'>c</sql></sqlMap>",False,'cols'),
        ('bare-invalid',BARE.replace('</select>',' <bad <></select>'),False,'cols'),
        ('bare-wrong-kind',BARE.replace("<sql id='cols'>c</sql>","<select id='cols'>c</select>"),False,'cols'),
        ('bare-duplicate',BARE.replace("</sql>","</sql><sql id='cols'>duplicate</sql>",1),False,None),
        ('bare-dynamic',BARE.replace("<include refid='cols'/>","<dynamic><include refid='cols'/></dynamic>"),False,None),
        ('bare-fragment-nested',BARE.replace("<select id='get'>","<sql id='get'>").replace("</select>","</sql>"),False,None),
        ('bare-empty',BARE.replace("<sql id='cols'>c</sql>","<sql id='cols'/>"),False,None),
        ('dotted',BARE.replace("<sqlMap>","<sqlMap namespace='Account'>").replace("id='cols'","id='Account.cols'",1),True,None),
        ('bare-opaque',BARE.replace("<include refid='cols'/>","<!-- <include refid='cols'/> --><![CDATA[<include refid='cols'/>]]>"),False,None),
        ('bare-entity',BARE.replace("refid='cols'","refid='&#99;ols'"),False,None),
    ]: add(name,{'a.xml':src},want=want,old_target=old_target)
    for name,tail,want in [
        ('modern-valid'," x &lt; 4</select>",True),
        ('modern-bad-token'," <bad <></select>",False),
        ('modern-bad-entity'," x &unknown;</select>",False),
        ('modern-bad-comment'," <!-- bad -- comment --></select>",False),
        ('modern-bad-closing'," x</select id='get'>",False),
        ('modern-cdata'," <![CDATA[x < 4]]></select>",True),
    ]: add(name,{'pom.xml':'<project/>','a.xml':MODERN+tail+'</mapper>'},want=want,legacy=False,old_target='cols')
    valid={'pom.xml':'<project/>','a.xml':MODERN+' x</select></mapper>'}
    add('modern-pi-peer',dict(valid,**{'peer.xml':"<mapper namespace='demo.Ops'><?legal data?><sql id='cols'>peer</sql></mapper>"}),legacy=False)
    add('modern-malformed-peer',dict(valid,**{'peer.xml':"<mapper namespace='demo.Ops' <sql id='cols'>bad</sql></mapper>"}),legacy=False)
    add('modern-config',dict(valid,**{'settings.xml':"<configuration><mappers><mapper resource='a.xml'/></mappers></configuration>"}),want=True,legacy=False)
    add('modern-restore',valid,want=True,legacy=False)
    return out

def measure(up,old,cli,probe,compiler_path,stage):
    compiler=json.loads(compiler_path.read_text())
    assert compiler['source_sha256']==SOURCE_SHA and compiler['driver_sha256']==digest(HERE/'compiler.py')
    original=exact_account(up)
    variants=cases(original)
    result=dict(upstream=PIN,source_sha256=SOURCE_SHA,driver_sha256=digest(__file__),
                compiler_receipt_sha256=digest(compiler_path),baseline_cli_sha256=digest(old),
                cli_sha256=digest(cli),graph_sdk_sha256=digest(probe),stage=stage,
                old_controls={},snapshots={},compiler_coverage={})
    with tempfile.TemporaryDirectory()as d:
        w=Path(d); root=w/'repo';root.mkdir(); warm=w/'warm.db';fresh=w/'fresh.db'
        env={**os.environ,'NO_COLOR':'1'}
        def run(exe,*args,input=None):
            p=subprocess.run([exe,*args],input=input,text=True,cwd=w,capture_output=True,timeout=60,
                env={**env,'LLVM_PROFILE_FILE':os.devnull}if exe==old else env)
            assert p.returncode==0,(args,p.stderr.splitlines()[-4:])
            return json.loads(p.stdout)
        def query(exe,db,*args):
            return run(exe,'--repo','r','--json','--db',db,*args)
        def put(cfg):
            desired=cfg['files']
            for p in root.rglob('*.xml'):
                if p.relative_to(root).as_posix() not in desired:p.unlink()
            for p,src in desired.items():
                target=root/p;target.parent.mkdir(parents=True,exist_ok=True);target.write_bytes(src.encode())
                assert digest(target)==sha_bytes(src.encode())
        def snapshot(db):
            def sort(rows):return sorted(rows,key=lambda x:json.dumps(x,sort_keys=True))
            with sqlite3.connect(db.resolve().as_uri()+'?mode=ro',uri=True)as cx:
                assert not cx.execute('SELECT 1 FROM file WHERE source IS NOT NULL').fetchone()
                files=[json.loads(s)for s, in cx.execute("SELECT data FROM file WHERE repo='r' ORDER BY path")]
                revision=cx.execute("SELECT revision FROM repo WHERE id='r'").fetchone()[0]
            for f in files:
                assert f.get('source')is None
                for field in ('nodes','edges','references'):f[field]=sort(f.get(field,[]))
                # Raw SQL body sentinels must not enter the graph.
                assert 'PRIVATE_FIXTURE_COLS' not in json.dumps(f)
            return dict(revision=revision,files=files)
        def observed(exe,db,cfg,sdk=True):
            state=snapshot(db);ids={n['id']:n for f in state['files']for n in f['nodes']}
            owner=cfg['owner'];source=next((f for f in state['files']if f['path']==owner),None)
            if source is None:return []
            all_refs=[e for e in source['edges']if e['kind']=='references']
            for e in all_refs:assert e['source']in ids and e['target']in ids
            actual=sorted((ids[e['source']]['name'],ids[e['target']]['name'],e['metadata']['basis'],e['line'],e['column']) for e in all_refs)
            if not sdk:return actual
            expected=[]
            if cfg['want']:
                src=cfg['files'][owner]
                before=src.split('<include refid=',1)[0]
                expected=[('getById' if owner.endswith('/Account.xml')else 'get',
                    'Account.cols' if "id='Account.cols'"in src else 'cols',
                    'ibatis2:include'if cfg['legacy']else 'mybatis:include',
                    before.count('\n')+1,len(before.rsplit('\n',1)[-1].encode('utf-16-le'))//2)]
            assert actual==expected,(owner,actual,expected)
            for e in all_refs:assert e['metadata']['runtimeVerified']is False
            for n in source['nodes']:
                if n['kind']!='method':continue
                oid=n['id']
                want={(e['source'],e['target'],e['line'],e['column'])for e in all_refs if e['source']==oid}
                query_result=run(probe,'callGraph',db,'r',input=json.dumps({'id':oid,'depth':1}))
                edges=query_result['result']['edges']
                got={(e['source'],e['target'],e['line'],e['column'])for e in edges if e['source']==oid and e['kind']=='references'}
                assert want==got and query_result['revision']==state['revision'],(want,got)
                for target in {e['target']for e in all_refs if e['source']==oid}:
                    impact=query(exe,db,'impact',target,'--depth','1')
                    reached={(e['from']['id'],e['to']['id'],e['line'],e['column'])for e in impact['edges']if e['kind']=='references' and e['to']['id']==target and e['from']['id']==oid}
                    assert reached=={x for x in want if x[1]==target} and impact['revision']==state['revision']
            return actual
        def compare(label,cfg,args=()):
            put(cfg)
            report=query(cli,warm,'sync',root,*args)
            if fresh.exists():fresh.unlink()
            fresh_args=tuple(x for x in args if x!='--no-scip-guard')
            query(cli,fresh,'index',root,*fresh_args)
            a,b=snapshot(warm),snapshot(fresh)
            assert a==b,label
            actual=observed(cli,warm,cfg)
            assert actual==observed(cli,fresh,cfg),label
            repeat=query(cli,warm,'sync',root,*args)
            assert not repeat['published'] and repeat['extracted']==0,label
            return dict(rows=actual,graph_sha256=sha_bytes(json.dumps(a,sort_keys=True).encode()),
                        revision=report['revision'],published=report['published'],extracted=report['extracted'],
                        reused=report['reused'],fixture_sha256={k:sha_bytes(v.encode())for k,v in cfg['files'].items()})
        # Baseline on actual old CLI; old generic bare-name edge and permissive
        # malformed modern edges must be visible, not inferred from code.
        for key,cfg in variants.items():
            if key!='original' and cfg['old_target'] is None:continue
            put(cfg); archive=w/'prior.db'
            if archive.exists():archive.unlink()
            query(old,archive,'index',root)
            got=observed(old,archive,cfg,False)
            if key=='original':assert got==[],got
            else:
                assert len(got)==1 and got[0][1]==cfg['old_target'],(key,got)
                assert got[0][2]==('same-file'if cfg['legacy']else 'mybatis:include')
            result['old_controls'][key]=got
        put(variants['original']);query(old,warm,'index',root)
        migration=query(cli,warm,'sync',root)
        if not stage:assert migration['published']
        elif not migration['published']:
            warm=w/'stage.db';query(cli,warm,'index',root)
        result['migration']={k:migration[k]for k in('revision','published','extracted','reused')}
        for label,cfg in variants.items():result['snapshots'][label]=compare(label,cfg)
        cover=w/'coverage.scip'
        for label,cfg,p in [
            ('owner',dict(variants['local'],want=False),'a.xml'),
            ('competing',variants['other-short'],'b.xml')
        ]:
            put(cfg);cover.write_bytes(scip(p,cfg['files'][p]))
            result['compiler_coverage'][label]=compare(label,cfg,('--scip',cover))
            result['compiler_coverage'][label+'-restore']=compare(label+'-restore',variants['local'],('--no-scip-guard',))
        assert digest(old)==result['baseline_cli_sha256'] and digest(cli)==result['cli_sha256'] and digest(probe)==result['graph_sdk_sha256']
    return result
if __name__=='__main__':
    a=argparse.ArgumentParser(description=__doc__)
    for name in ('upstream','old','cli','probe','compiler','out'):a.add_argument(name,type=Path)
    a.add_argument('--stage',action='store_true');v=a.parse_args()
    report=measure(*(getattr(v,n).resolve()for n in ('upstream','old','cli','probe','compiler')),v.stage)
    v.out.write_text(json.dumps(report,indent=2)+'\n')
    print(len(report['snapshots']),len(report['compiler_coverage']),len(report['old_controls']))
