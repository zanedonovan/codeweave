#!/usr/bin/env python3
"""Actual CLI/SQLite + syntax-only C compiler; no checkout sources are run."""
from pathlib import Path
import argparse,hashlib,json,sqlite3,subprocess,tempfile
H=Path(__file__).resolve().parent
def sha(p):return hashlib.sha256(p.read_bytes()).hexdigest()
C=r"""static const char marker = '"'; /* " // */ typedef void (*Fn)(void);
static void real(void) {}
static void decoy(void) {}
static const char *example = "callbacks[0]();";
static Fn callbacks[] = {real};
static void caller(void) { /* 🧭 callbacks[0](); */ callbacks[0](); }
"""
T='''{
  "title":"🧭 sections/decoy.liquid",
  "sections":{
    "main": {"comment":"🧭","type":"real"},
    "unlisted": {"type":"missing-in-A"}
  }
}
'''
def run(cli,legacy):
 with tempfile.TemporaryDirectory() as work:
    root=Path(work)/'source';root.mkdir();db=Path(work)/'archive.db'
    def put(p,s):
        f=root/p;f.parent.mkdir(parents=True,exist_ok=True);f.write_bytes(s.replace('\n','\r\n').encode())
    def syntax():
        r=subprocess.run(['gcc','-std=c11','-pedantic-errors','-fsyntax-only',root/'tables.c'],capture_output=True,timeout=10)
        assert r.returncode==0,r.stderr
    def snap(file,action,*extra):
        run=subprocess.run([cli,'--db',file,'--repo','proof',action,root,'--json',*extra],capture_output=True,timeout=30)
        assert run.returncode==0,run.stderr
        res=json.loads(run.stdout);c=sqlite3.connect(f'file:{file}?mode=ro',uri=True)
        try:
            rows=[json.loads(x)for x, in c.execute('SELECT data FROM file ORDER BY path')]
            assert not c.execute('SELECT 1 FROM file WHERE source IS NOT NULL').fetchone()
            ns={n['id']:(f['path'],n['kind'],n['name'])for f in rows for n in f['nodes']}
            edges=sorted((ns[e['source']],ns[e['target']],e['kind'],e.get('line')or 0,e.get('column')or 0,json.dumps(e.get('metadata'),sort_keys=True))for f in rows for e in f['edges'])
            refs=sorted((f['path'],r['referenceName'],r['line'],r['column'])for f in rows for r in f['references'])
            imports=sorted((f['path'],n['name'],n.get('signature')or '')for f in rows for n in f['nodes']if n['kind']=='import')
            assert str(root) not in json.dumps([ns.values().__repr__(),edges,refs,imports])
        finally:c.close()
        return (edges,refs,imports),res['revision']
    def inspect(act='sync'):
        results,rev=snap(db,act)
        with tempfile.TemporaryDirectory()as w:
            assert snap(Path(w)/'fresh.db','index')[0]==results
        return results,rev
    tpl='A/templates/customers/test.json'
    for name in ['A/sections/real','A/sections/alternative','A/sections/decoy','B/sections/real','B/sections/missing-in-A']:
        put(name+'.liquid','<div>test</div>\n')
    put('B/templates/alternate.json','{"sections":{"alt":{"type":"real"}}}')
    put('A/sections/decoy.json','{"sections":{"other":{"type":"real"}}}')
    put('A/layout/theme.liquid',"""{% comment %}{% render 'hidden' %}{% endcomment %}
{% raw %}{% include 'hidden' %}{% endraw %}
{%- render 'shown' -%}""")
    put(tpl,T);put('tables.c',C);syntax()
    old,rev=inspect('index');assert inspect()==(old,rev)
    def links(x,path):return [(b[0],l,c)for a,b,k,l,c,m in x[0]if a[0]==path and k=='references' and b[1]=='file']
    # The source contains an unmatched double quote in an otherwise valid C
    # comment, immediately after a character literal. A regex-only scanner can
    # hide the real typedef to the end of the line.
    all_c=[(b[2],l,c,json.loads(m))for a,b,k,l,c,m in old[0]if a[2]=='caller' and k=='calls']
    ccase=[(b,l,c) for b,l,c,m in all_c if b in ('real','decoy')];assert [a[0] for a in ccase]==([] if legacy else ['real']),ccase
    wanted='A/sections/real.liquid';col=len('    "main": {"comment":"🧭","type":"'.encode('utf-16-le'))//2
    link=links(old,tpl);assert link==([]if legacy else[(wanted,4,col)]),link
    assert links(old,'B/templates/alternate.json')==([] if legacy else [('B/sections/real.liquid',1,28)])
    assert not links(old,'A/sections/decoy.json')
    assert [n for p,n,_ in old[2]if p.endswith('layout/theme.liquid')]==['shown']
    assert [s for p,n,s in old[2]if n=='shown']==(['']if legacy else ["{%- render 'shown'"])
    # Observed versioned SCIP text, not an unverified claim to own a path.
    def varint(n):
        out=bytearray()
        while n>=128:out.append(128+(n&127));n>>=7
        out.append(n);return bytes(out)
    def fld(k,data):return varint((k<<3)|2)+varint(len(data))+data
    for selected in (tpl,wanted):
        source_text=(root/selected).read_bytes()
        doc=fld(1,selected.encode())+fld(5,source_text)+b'\x30\x01'
        with tempfile.TemporaryDirectory() as w:
            scip=Path(w)/'compiler.scip';scip.write_bytes(fld(2,doc))
            covered,_=snap(Path(w)/'coverage.db','index','--scip',scip)
            assert not links(covered,tpl),('SCIP',selected,links(covered,tpl))
    changes={
        'pathlike':'"../sections/real"','unrelated_sibling':'"missing-in-A"','malformed':'bad',
        'mixed':'["real"]','computed':'"{{ choose }}"','duplicate_type':'"real","type":"alternative"',
        'escaped_duplicate':'"real","t\\u0079pe":"alternative"',
    }
    for label,replacement in changes.items():
        put(tpl,T.replace('"type":"real"','"type":'+replacement));g,_=inspect();assert not links(g,tpl),(label,links(g,tpl))
    put(tpl,'{"sections":{"x":{"type":"real"},"x":{}}}');assert not links(inspect()[0],tpl)
    put(tpl,'{"sections":{"x":{"type":"real"}},"sections":{}}');assert not links(inspect()[0],tpl)
    put(tpl,T.replace('"type":"real"','"type":"alternative"'));alt=links(inspect()[0],tpl);assert [s[0]for s in alt]==([]if legacy else['A/sections/alternative.liquid'])
    put(tpl,T);(root/wanted).unlink();assert not links(inspect()[0],tpl)
    put(wanted,'<div>test</div>\n');assert inspect()==(old,rev)
    put('tables.c',C.replace('= {real}', '= {decoy}'));syntax();g,_=inspect()
    revised=[b[2] for a,b,k,*_ in g[0]if a[2]=='caller' and k=='calls' and b[2]in('real','decoy')];assert revised==([]if legacy else ['decoy']),revised
    put('tables.c',C);assert inspect()==(old,rev)
    return dict(binary_sha256=sha(cli),script_sha256=sha(Path(__file__)),compiler=subprocess.check_output(['gcc','--version'],text=True).splitlines()[0],
                table_calls=ccase,edited_table_targets=revised,theme_target=link,expected_utf16_column=col,section_replaced=alt,
                negative_edited_cases=list(changes)+['duplicate_entry','duplicate_root','missing_local_target'],fresh_warm_noop_restored=True,
                compiler_only=True,executed_fixture=False,scip_endpoint_veto=[tpl,wanted])
if __name__=='__main__':
    a=argparse.ArgumentParser();a.add_argument('cli',type=Path);a.add_argument('out',type=Path);a.add_argument('--legacy',action='store_true');p=a.parse_args();p.out.write_text(json.dumps(run(p.cli.resolve(),p.legacy),indent=2)+'\n')
