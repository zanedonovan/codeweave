#!/usr/bin/env python3
"""Read only graph rows after running the public CLI; no analyzed fixture is executed."""
from pathlib import Path
import argparse,hashlib,json,sqlite3,subprocess,tempfile
def sha(p):return hashlib.sha256(p.read_bytes()).hexdigest()
def run(cli,legacy):
 with tempfile.TemporaryDirectory() as w:
    w=Path(w).resolve();root=w/'src';db=w/'current.db'
    def write(path,s):p=root/path;p.parent.mkdir(parents=True,exist_ok=True);p.write_text(s)
    def read(archive,cmd):
        reply=json.loads(subprocess.check_output([cli,'--db',archive,'--repo','proof',cmd,root,'--json'],timeout=45))
        with sqlite3.connect(f'file:{archive}?mode=ro',uri=True)as c:
            assert not c.execute('SELECT 1 FROM file WHERE source IS NOT NULL').fetchone()
            rows=[json.loads(s) for s, in c.execute('SELECT data FROM file ORDER BY path')]
            # Database BLOBs holding compiled runtime paths are not exported
            # here. Check stored facts themselves expose no path literal.
            serialized=json.dumps(rows,ensure_ascii=False)
            assert str(w) not in serialized, 'machine path present in graph facts'
        ns={n['id']:(f['path'],n['kind'],n['name'],n['startLine'],n['startColumn'])for f in rows for n in f['nodes']}
        edges=sorted((ns[e['source']],ns[e['target']],e['kind'],e.get('line'),e.get('column'),json.dumps(e.get('metadata'),sort_keys=True))for f in rows for e in f['edges'])
        return dict(nodes=sorted(ns.values()),edges=edges),reply['revision']
    def snapshot(cmd='sync'):
        a,rev=read(db,cmd);fresh=w/'fresh.db'
        if fresh.exists():fresh.unlink()
        b,_=read(fresh,'index');assert a==b
        return a,rev
    d=(root/'lib').as_posix()
    def entry(pattern=None,expr=None):
        pat=pattern if pattern is not None else json.dumps(d+'/?.lua')
        return '-- harmless 🧭 marker\r\npackage.path = '+pat+'\r\nlocal codec = '+(expr or 'require("pkg.codec")')+'\r\nreturn codec\n'
    def target(g):
        return [(l,c,json.loads(m))for a,b,k,l,c,m in g['edges']if a[0]=='entry.lua' and k=='imports' and b[:2]==('lib/pkg/codec.lua','file')]
    write('entry.lua',entry());write('lib/pkg/codec.lua','local M = {}\nreturn M\n')
    write('other/pkg/codec.lua','return {}');write('noscope.lua','local other=require("pkg.codec")')
    write('nested.lua','-- require("comment")\nlocal a=require("piece"..".tail"); local b=require(choose("inner")); require("direct.name")')
    write('roblox.luau','local x=require(script:WaitForChild("Kid")); local y=require("real.name")')
    write('local.lua','local function require(n) return n end\nlocal x=require("false.local")')
    write('Rcalls.R','library(help=docpkg)\nrequire(pkgname,character.only=TRUE)\nlibrary(other,character.only=FALSE)\nbase::requireNamespace("stats",quietly=TRUE)\nsource(input_name)\nsource("./helpers.R")\nforeign::library(fakepkg)\nloadNamespace("unsupported", quietly=TRUE)\n')
    write('masked.R','library <- function(...) 1\nlibrary(fake)\nbase::library(real)\n')
    write('same.R','stats <- 1\nlibrary(stats)\n')
    origin,first=snapshot('index')
    ns={p:sorted(n for path,k,n,l,c in origin['nodes']if path==p and k=='import')for p in ('nested.lua','roblox.luau','local.lua','Rcalls.R','masked.R')}
    expected={'nested.lua':['direct.name','inner','piece'] if legacy else ['direct.name'],
        'roblox.luau':['Kid','real.name']if legacy else ['real.name'],'local.lua':['false.local']if legacy else [],
        'Rcalls.R':sorted(['docpkg','pkgname','other','stats','input_name','./helpers.R','fakepkg','unsupported']if legacy else ['other','stats','./helpers.R']),
        'masked.R':['fake','real']if legacy else ['real']}
    assert ns==expected,(ns,expected)
    wrong=[(a,b)for a,b,k,*_in_ in origin['edges']if a[0]==b[0]=='same.R' and k=='imports' and b[1:3]==('variable','stats')]
    assert bool(wrong)==legacy,wrong
    witness=target(origin);assert len(witness)==(0 if legacy else 1),witness
    if not legacy:assert witness[0]==(3,len('local codec = '),{'basis':'lua-explicit-checkout-search-pattern','runtimeVerified':False}),witness
    for a,b,k,*_ in origin['edges']:
        assert not(a[0]=='noscope.lua' and k=='imports' and b[1]=='file')
    assert snapshot()==(origin,first)
    edits={}
    for name,p in [('relative','"./lib/?.lua"'),('concatenated',json.dumps(d)+'.."/?.lua"'),('fallback-search-list',json.dumps(d+'/?.lua;other/?.lua')),('parent',json.dumps(d+'/../lib/?.lua')),('outside',json.dumps(str(w/'other')+'/?.lua'))]:
        write('entry.lua',entry(p));g,_=snapshot();assert not target(g),name;edits[name]=0
    write('entry.lua',entry(expr='require("pkg"..".codec")'));g,_=snapshot();assert not target(g)
    write('entry.lua',entry());assert snapshot()==(origin,first)
    write('entry.lua',entry()+'if (\n');bad=subprocess.run([cli,'--db',db,'--repo','proof','sync',root,'--json'],capture_output=True,timeout=40)
    assert bad.returncode!=0
    with sqlite3.connect(f'file:{db}?mode=ro',uri=True)as c:
        assert c.execute("select revision from repo where id='proof'").fetchone()==(first,)
    write('entry.lua',entry());assert snapshot()==(origin,first)
    moved=w/'moved';root.rename(moved);root=moved
    g,second=snapshot();assert not target(g)
    if not legacy:assert second!=first
    return dict(binary_sha256=sha(cli),script_sha256=sha(Path(__file__)),actual_imports=ns,
        local_variable_false_target=bool(wrong),direct_target=witness,edited=edits,
        move=dict(before=len(witness),after=len(target(g)),revision_changed=(second!=first)),
        published_before_invalid_parse_preserved=True,cold_warm_fresh_equal=True,fixture_execution=False)
if __name__=='__main__':
    a=argparse.ArgumentParser();a.add_argument('cli',type=Path);a.add_argument('output',type=Path);a.add_argument('--legacy',action='store_true');p=a.parse_args();p.output.write_text(json.dumps(run(p.cli.resolve(),p.legacy),indent=2)+'\n')
