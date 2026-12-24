#!/usr/bin/env python3
"""Real published CFML factory evidence and lifecycle controls; no CFML execution."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import sqlite3
import subprocess
import tempfile

SRC = 'handlers/Run.cfc'
ONE = 'svc/One.cfc'
TWO = 'svc/Two.cfc'
ONE_BODY = 'component { public function save(any v) { return v; } }'
TWO_BODY = 'component { function save() { return 2; } }'
CLASSIC = 'var x=createObject("component","svc.One"); return x.save(1);'
MODERN = 'var y=CreateObject(\'svc.Two\'); return y.save();'
CONSTRUCTOR = 'var z=new svc.One(); return z.save(1);'
BASIS = {'basis': 'cfml-literal-factory', 'runtimeVerified': False}
CHECK = r"""
const path=require('node:path');
const fs=require('node:fs');
const {Parser,Language}=require(process.argv[1]);
(async()=>{
  await Parser.init();
  const p=new Parser; p.setLanguage(await Language.load(process.argv[2]));
  const cases=JSON.parse(fs.readFileSync(0,'utf-8'));
  const out={};
  for(const [name,source] of Object.entries(cases)){
    const t=p.parse(source); if(!t) throw new Error('no source tree');
    const functions=t.rootNode.descendantsOfType('call_expression');
    const factories=functions.filter(n=>n.childForFieldName('function')?.text.toLowerCase()==='createobject')
      .map(n=>({form:n.childForFieldName('function').type,arguments:n.childForFieldName('arguments').namedChildren.map(x=>x.type),line:n.startPosition.row+1}));
    out[name]={hasError:t.rootNode.hasError,factories};
    t.delete();
  }
  console.log(JSON.stringify(out));p.delete();
})().catch(err=>{console.error(err);process.exit(1)});
"""


def source(classic=CLASSIC, modern=MODERN, other='', header='component'):
    return (f'/* 🦀 */ {header} {{\r\n'
            f' /* 🐋 */ function classic(){{ {classic} }}\r\n'
            f' function modern(){{ {modern} }}\r\n'
            f' function constructorControl(){{ {CONSTRUCTOR} }}\r\n'
            f' {other}\r\n}}\r\n')


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def digest(obj):
    return hashlib.sha256(json.dumps(obj, sort_keys=True).encode()).hexdigest()


def scip(path, text):
    # A real authoritative document with matching source, no asserted occurrences.
    def vi(n):
        b = bytearray()
        while n >= 128:
            b.append((n & 127) | 128)
            n >>= 7
        b.append(n)
        return b
    def fld(k, v):
        return vi(k * 8 + 2) + vi(len(v)) + v
    return fld(2, fld(1, path.encode()) + fld(5, text.encode()) + vi(6 * 8) + vi(1))


def run(upstream, cli, legacy):
    record = dict(upstream=subprocess.check_output(['git', '-C', upstream, 'rev-parse', 'HEAD'],
                                                   text=True).strip(),
                  cli_sha256=sha(cli), script_sha256=sha(Path(__file__)),
                  legacy=legacy, snapshots={}, target_hashes={}, compiler_coverage={},
                  cfml_runtime_executed=False)
    assert record['upstream'] == '0be8aa41994daa80a3f2262bed4c6ff12dc4494b'
    wasm = upstream/'src/extraction/wasm/tree-sitter-cfscript.wasm'
    record['pinned_wasm_sha256'] = sha(wasm)
    runtime=upstream/'node_modules/web-tree-sitter/tree-sitter.cjs'
    record['wasm_runtime_sha256'] = sha(runtime)
    record['wasm_runtime_binary_sha256'] = sha(runtime.with_name('tree-sitter.wasm'))
    record['upstream_lock_sha256']=sha(upstream/'package-lock.json')
    initial = source()
    cases = {}
    with tempfile.TemporaryDirectory() as work:
        w = Path(work)
        root = w/'src'
        db = w/'primary.db'
        env = dict(os.environ, LLVM_PROFILE_FILE=os.environ.get('LLVM_PROFILE_FILE', str(w/'%m.profraw')))

        def put(path, text):
            p = root/path
            p.parent.mkdir(parents=True, exist_ok=True)
            p.write_bytes(text.encode())
            return p

        def run_cli(db, action, *args):
            reply = subprocess.run([cli, '--db', db, '--repo', 'proof', action, root, *args, '--json'],
                                   env=env, capture_output=True, timeout=100)
            assert reply.returncode == 0, (action, reply.stderr.decode()[-1500:])
            return json.loads(reply.stdout)

        def graph(db):
            with sqlite3.connect(f'file:{db}?mode=ro', uri=True) as c:
                assert not c.execute('SELECT 1 FROM file WHERE source IS NOT NULL').fetchone()
                rows = [json.loads(v) for v, in c.execute('SELECT data FROM file ORDER BY path')]
            nodes = {n['id']: (f['path'], n['kind'], n['name'], n['qualifiedName'], n['startLine'], n['startColumn'])
                     for f in rows for n in f['nodes']}
            edges = sorted((nodes[e['source']], nodes[e['target']], e['kind'], e.get('line'), e.get('column'),
                            json.dumps(e.get('metadata'), sort_keys=True))
                           for f in rows for e in f['edges'])
            return {'nodes': sorted(nodes.values()), 'edges': edges}

        def seen(snapshot):
            rows = [(a[2], (b[0], b[2], line, col, json.loads(meta)))
                    for a, b, k, line, col, meta in snapshot['edges']
                    if a[0] == SRC and a[2] in {'classic', 'modern', 'constructorControl'}
                    and b[2].casefold() == 'save' and k == 'calls']
            result = dict(rows)
            assert len(result)==len(rows), ('competing member edges', rows)
            return result

        def compare(label, eligible, *, mode='sync', now=initial):
            reply = run_cli(db, mode)
            actual = graph(db)
            fresh = w/'fresh.db'
            if fresh.exists():
                fresh.unlink()
            run_cli(fresh, 'index')
            assert actual == graph(fresh), label
            want = set(eligible)
            if legacy:
                want &= {'constructorControl'}
            actual_seen = seen(actual)
            assert set(actual_seen) == want, (label, actual_seen, want)
            for name in want:
                target, member, line, col, metadata = actual_seen[name]
                expected_target = TWO if name == 'modern' else ONE
                assert (target, member) == (expected_target, 'save'), (label, name, actual_seen)
                expected_text = {'classic': 'x.save', 'modern': 'y.save', 'constructorControl': 'z.save'}[name]
                expected_location = [(n+1, len(body.split(expected_text)[0].encode('utf-16-le'))//2)
                                     for n, body in enumerate(now.splitlines()) if expected_text in body]
                assert expected_location == [(line, col)], (label, name, expected_location, actual_seen)
                expected_basis = {'basis': 'cfml-declared-receiver', 'runtimeVerified': False} if name == 'constructorControl' else BASIS
                assert metadata == expected_basis, (label, name, metadata)
            record['snapshots'][label] = dict(graph=digest(actual), files_extracted=reply['extracted'],
                                               reused=reply['reused'], calls=actual_seen)
            cases[label] = now
            return actual

        for p, s in {SRC: initial, ONE: ONE_BODY, TWO: TWO_BODY,
                     'decoy/One.cfc': ONE_BODY, 'decoy/Two.cfc': TWO_BODY}.items():
            put(p, s)
        record['fixture_sha256'] = {p: sha(root/p) for p in (SRC, ONE, TWO, 'decoy/One.cfc', 'decoy/Two.cfc')}
        all_calls = {'classic','modern','constructorControl'}
        cold = compare('cold', all_calls, mode='index')
        assert compare('noop', all_calls) == cold
        factory_veto = {'constructorControl'}
        classic_veto = {'modern','constructorControl'}
        for label, src, want in [
            ('factory_method_shadow', source(other='function CREATEOBJECT(){ return 1; }'), factory_veto),
            ('scope_escape', source(other='function set(){ var alias=variables; }'), factory_veto),
            ('indirect_eval', source(other="function setup(){ setVariable('Create' & 'Object',other); }"), factory_veto),
            ('component_inheritance', source(header='component extends="External"'), factory_veto),
            ('dynamic_path', source(classic="var x=CreateObject('svc.' & name); return x.save(1);"), classic_veto),
            ('wrong_type', source(classic="var x=CreateObject('java','svc.One'); return x.save(1);"), classic_veto),
            ('reassigned', source(classic="var x=CreateObject('svc.One'); x=other; return x.save(1);"), classic_veto),
            ('unqualified', source(classic="var x=CreateObject('One'); return x.save(1);"), classic_veto),
        ]:
            put(SRC, src)
            compare(label, want, now=src)
        put(SRC, initial)
        assert compare('restored_source', all_calls) == cold
        for label, body, want in [
            ('target_replaces_member', 'component {function save(any v){return v;} this.save=function(z){return z;};}', {'modern', 'constructorControl'}),
            ('target_extends_unknown', 'component extends="External" {function save(any v){return v;}}', {'modern', 'constructorControl'}),
            ('wrong_arity', 'component {public function save() {return 1;}}', {'modern', 'constructorControl'}),
            ('static_method', 'component {public static any function save(any v) {return v;}}', {'modern', 'constructorControl'}),
            ('optional_default', 'component {public function save(any v=0) {return v;}}', {'modern', 'constructorControl'}),
            ('private_member', 'component {private function save(any v) {return v;}}', {'modern'}),
            ('tag_without_arity', '<cfcomponent><cffunction name="save"><cfreturn 1></cffunction></cfcomponent>', {'modern', 'constructorControl'}),
            ('duplicate_member', 'component {function save(any v){return v;} function SAVE(){return 1;}}', {'modern'}),
        ]:
            record['target_hashes'][label] = sha(put(ONE, body))
            compare(label, want)
        put(ONE, ONE_BODY)
        for label, alias in [('nearer_component','handlers/svc/One.cfc'), ('casefold_competitor','svc/one.cfc')]:
            path=put(alias, ONE_BODY)
            compare(label, {'modern'})
            path.unlink()
        (root/ONE).unlink()
        compare('removed_target', {'modern'})
        put(ONE, ONE_BODY)
        assert compare('restored_target', all_calls) == cold
        # The independent compiler-ownership boundary is an actual CLI SCIP
        # overlay of matching source, not a manually constructed graph or compiler run.
        for n, path in enumerate([SRC, ONE, TWO]):
            art = w/f'owner{n}.scip'
            art.write_bytes(scip(path, (root/path).read_bytes().decode()))
            target_db = w/f'owner{n}.db'
            reply = run_cli(target_db, 'index', '--scip', art)
            assert reply['scip']['coveredFiles']==1
            got = seen(graph(target_db))
            want = set() if path == SRC else ({'modern'} if path == ONE else {'classic','constructorControl'})
            if legacy:
                want &= {'constructorControl'}
            assert set(got)==want, (path, got, want)
            record['compiler_coverage'][path] = {'artifact_sha256':sha(art),'calls':got,'covered':1}
        # Actual pinned reference parser observations on the same literal input
        # bytes; syntax alone is not CF compiler/runtime success.
        wasm_cases = json.loads(subprocess.check_output(
            ['node', '-e', CHECK, runtime, wasm],
            input=json.dumps(cases), text=True, env=env, timeout=60))
        assert not wasm_cases['cold']['hasError']
        assert [x['arguments'] for x in wasm_cases['cold']['factories']] == [['string','string'], ['string']]
        assert not wasm_cases['wrong_type']['hasError'] and not wasm_cases['factory_method_shadow']['hasError']
        record['wasm_syntax'] = wasm_cases
        record['source_hashes'] = {k:hashlib.sha256(v.encode()).hexdigest() for k,v in cases.items()}
    return record


if __name__ == '__main__':
    a = argparse.ArgumentParser(description=__doc__)
    for name in ('upstream','cli','output'):
        a.add_argument(name, type=Path)
    a.add_argument('--legacy', action='store_true')
    ns = a.parse_args()
    result=run(ns.upstream.resolve(), ns.cli.resolve(), ns.legacy)
    ns.output.write_text(json.dumps(result, indent=2, ensure_ascii=False)+'\n')
    print(f"{len(result['snapshots'])} actual warm/fresh snapshots; {len(result['compiler_coverage'])} SCIP owner controls")
