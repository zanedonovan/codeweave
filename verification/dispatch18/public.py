"""Public read-only explore on real SQLite; compare persisted edge multisets before/after queries."""
import hashlib,json,sqlite3,subprocess,sys,tempfile
from pathlib import Path
H=lambda p: hashlib.sha256(Path(p).read_bytes()).hexdigest()
def measure(exe,sdk):
    ids=[H(exe),H(sdk)];checks=[]
    def test(name,cond):
        if not cond: raise AssertionError(name)
        checks.append(name)
    def scan(s):return json.loads(subprocess.check_output([sdk],input=json.dumps(dict(language='python',body=s,line=3)).encode()))
    def py(code):return 'def f(obj, other):\n    h = getattr(obj, "act_" + other)\n    '+code.replace('\n','\n    ')
    good=scan(py('return h()'))
    test('immediate lexical call, exact owner row; literal prefix is not an exact key',len(good)==1 and good[0]['keyBasis']=='literal prefix' and good[0]['line']==4)
    for k,v in [('tuple','h, x = other, 1'),('augmented','h += other'),('walrus','(h := other)'),('nested','if other:\n    h()'),('return value','return h')]:
        test('reject '+k+' before later use',not scan(py(v+'\nreturn h()')))
    test('many sequential uncalled bindings: no inferred targets',not scan('def f(obj):\n'+''.join(f'    h{i} = getattr(obj, "act")\n' for i in range(500))+'    return 0'))
    with tempfile.TemporaryDirectory()as d:
        d=Path(d);db=d/'graph.db';p=d/'project';p.mkdir()
        (p/'router.ts').write_text("export function routeSave(x: number) {\n  table['save'](x);\n}\nexport function routeAny(x: string) { table[x](0); }\nexport function routeLinked(x: number) { table['save'](x); return hop(x); }\nfunction hop(x: number) { return onSave(x); }\nexport function onSave(x: number) { return x; }\n")
        (p/'clipped.ts').write_text("export function clipped(x: number) {\n"+"// payload\n"*400+"table['save'](x);\n}\n")
        def run(*args,repo='sample'):return json.loads(subprocess.check_output([exe,'--repo',repo,'--db',db,*args],timeout=45))
        def all_edges():
            with sqlite3.connect(f'file:{db}?mode=ro',uri=True)as c:
                return {t:c.execute('select * from '+t+' order by '+fields).fetchall()for t,fields in [('edge','1,2,3,4,5,6,7'),('ref','1,2,3,4,5,6')]}
        def explore(*a,repo='sample'):return run('explore',*a,repo=repo)
        file=p/'router.ts'
        run('index',p,'--store-source');before=all_edges()
        r=explore('routeSave onSave');h=r.get('dynamicSites',[]);test('source-anchored routeSave literal & explicitly named lexical suggestion',len(h)==1 and h[0]['form']=='computed-call' and h[0]['filePath']=='router.ts' and (h[0]['line'],h[0]['column'])==(2,2) and h[0]['key']=='save' and h[0]['keyBasis']=='literal spelling' and [n['name']for n in h[0]['lexicalSuggestions']]==['onSave'] and 'not a call edge' in h[0]['evidence'])
        test('native callee API still cannot reach guessed onSave',not any(n['name']=='onSave' for n in run('callees','routeSave')['nodes']))
        h=explore('routeAny onSave').get('dynamicSites',[]);test('runtime computed name no key/no target suggestions',len(h)==1 and 'key'not in h[0] and 'lexicalSuggestions'not in h[0])
        h=explore('routeAny nonexistentPeer').get('dynamicSites',[]);test('unresolved query peer, existing own syntax only',len(h)==1 and h[0]['repo']=='sample' and not h[0].get('lexicalSuggestions'))
        test('connected two-hop path suppresses even a genuine computed call','dynamicSites'not in explore('routeLinked onSave'))
        test('single-name query has no boundary suggestion','dynamicSites'not in explore('routeAny'))
        test('clipped callable body never yields syntax hints','dynamicSites'not in explore('clipped onSave'))
        test('every read preserves entire edge and reference multisets',all_edges()==before)
        actual=file.read_bytes();file.write_text('export function routeSave(x: number) { return x; }\n')
        test('checkout edit without sync cannot replace retained source',explore('routeSave onSave').get('dynamicSites',[{}])[0].get('key')=='save')
        file.write_bytes(actual);p2=d/'other';p2.mkdir();(p2/'peer.ts').write_text('export function otherSave(){return 2;}\n');run('index',p2,'--store-source',repo='foreign')
        h=explore('routeSave otherSave').get('dynamicSites',[]);test('no other-repository lexical suggestion',len(h)==1 and 'lexicalSuggestions'not in h[0])
        (p/'dupe.ts').write_text('export function onSave(x:number){return x+1;}\n');run('sync',p,'--store-source')
        test('two same-named query peers abstain instead of arbitrarily selecting one','dynamicSites'not in explore('routeSave onSave'))
        run('sync',p,'--no-store-source')
        test('query cannot reopen present checkout when archive does not retain source','dynamicSites'not in explore('routeAny nonexistentPeer'))
        test('handles executable same code site for two real alternatives without static claims',subprocess.check_output(['node','-e',"const table={save:()=>1,send:()=>2}; const run=key=>table[key](); console.log(JSON.stringify([run('save'),run('send')]))"]).strip()==b'[1,2]')
    test('inspected binaries unchanged',ids==[H(exe),H(sdk)])
    return dict(cli_sha256=ids[0],sdk_sha256=ids[1],script_sha256=H(__file__),checks=checks,scope='Actual public JSON source-only hints vs graph and source retention. Does not implement or assert upstream Markdown presentation or general whole-program registry dispatch.')
if __name__=='__main__':
    exe,sdk,out=map(lambda x:Path(x).resolve(),sys.argv[1:]);d=measure(exe,sdk);out.write_text(json.dumps(d,indent=2)+'\n');print(len(d['checks']))
