"""Read-only actual observer for the P131 flattened interface fixture.

The caller supplies an ownership-checked command executor. There is deliberately
no subprocess fallback or synthetic fixture DB writer. Each snapshot preserves
raw SQLite and CLI/SDK replies alongside the normalized rule input.
"""
from hashlib import sha256
from pathlib import Path
import json
import sqlite3
import tempfile
from contextlib import closing

from semantic_policy import PIN, key, need
from source_truth_v2 import INTERFACE_SUITE_SHA, SELECTOR_SHA, interface_plan, same

REPO = 'controlled'


def digest(path):
    with Path(path).open('rb') as stream:
        from hashlib import file_digest
        return file_digest(stream, 'sha256').hexdigest()


def hashes(files):
    return {path: sha256(body.encode()).hexdigest() for path, body in files.items()}


def natural(node):
    return [node[k] for k in ('filePath', 'kind', 'name', 'startLine', 'endLine')]


def select_identity(nodes, endpoint):
    found = [n['id'] for n in nodes if key(n['natural']) == key(endpoint)]
    need(len(found) == 1, 'missing or ambiguous exact natural endpoint')
    return found[0]


def pinned_observation(conn):
    # Full pinned read view across an actual sync transaction; rows are sorted
    # canonically, preserving multiplicity without relying on rowid allocation.
    result = {}
    for table in ('repo', 'file', 'node', 'edge', 'ref', 'raw_cache', 'virtual_site',
                  'direct_call_site', 'qualified_call_publication'):
        fields = {'repo': 'id,revision', 'file': 'repo,path,data,source',
                  'node': 'repo,id,path,kind,name,start_line,end_line,scip,data'}.get(table, '*')
        rows = [list(r) for r in conn.execute(f'SELECT {fields} FROM {table}')]
        result[table] = sorted(rows, key=key)
    return result


def sqlite_observation(db, inputs, pair):
    """One read transaction; no SQL text emitted from fixture-controlled input."""
    with sqlite3.connect(Path(db).resolve().as_uri() + '?mode=ro', uri=True) as conn:
        conn.execute('BEGIN')
        rows = lambda query: [list(row) for row in conn.execute(query)]
        repos = rows('SELECT id,revision FROM repo ORDER BY id')
        need(len(repos) == 1 and repos[0][0] == REPO, 'unexpected repo inventory')
        revision = repos[0][1]
        tables = {
            'file': rows('SELECT repo,path,data,source FROM file ORDER BY repo,path'),
            'node': rows('SELECT repo,id,path,kind,name,start_line,end_line,scip,data FROM node ORDER BY repo,id'),
            'edge': rows('SELECT repo,src,dst,kind,line,col,provenance FROM edge ORDER BY 1,2,3,4,5,6,7'),
            'ref': rows('SELECT repo,src,kind,line,col,scip FROM ref ORDER BY 1,2,3,4,5,6'),
            'raw_cache': rows('SELECT repo,key,data FROM raw_cache ORDER BY repo,key'),
            'virtual_site': rows('SELECT repo,src,dst,line,col FROM virtual_site ORDER BY 1,2,3,4,5'),
            'direct_call_site': rows('SELECT repo,src,dst,line,col,certified FROM direct_call_site ORDER BY 1,2,3,4,5,6'),
            'qualified_call_publication': rows('SELECT repo,revision FROM qualified_call_publication ORDER BY repo'),
        }
        need(all(row[0] == REPO for rs in tables.values() for row in rs), 'foreign persisted evidence')
    publications = tables['qualified_call_publication']
    need(len(publications) == 1, 'missing or ambiguous qualification publication')
    nodes = [{'id': row[1], 'natural': row[2:7]} for row in tables['node']]
    need(len({n['id'] for n in nodes}) == len(nodes), 'duplicate persisted node ID')
    by_id = {n['id']: n['natural'] for n in nodes}
    for row in tables['node']:
        payload = json.loads(row[8]); same(payload['id'], row[1], 'node ID payload mismatch')
        same(natural(payload), row[2:7], 'node natural payload mismatch')
        same(payload.get('scipSymbol'), row[7], 'node SCIP payload mismatch')
    ids = [select_identity(nodes, pair[i]) for i in (0, 2)]
    selected = lambda a, b, k: [a, b] == ids
    published = {}; occurrences = []; raw_occurrences = []
    for _, path, data, source in tables['file']:
        payload = json.loads(data)
        same(payload['path'], path, 'file payload/path mismatch')
        need(source is None and payload.get('source') is None, 'unexpected source retention')
        published[path] = payload['contentHash']
        for node in payload['nodes']:
            need(node['id'] in by_id, 'published file contains unknown node')
            same(natural(node), by_id[node['id']], 'published file node identity mismatch')
            same(node['filePath'], path, 'published node owner file mismatch')
        for edge in payload['edges']:
            if selected(edge['source'], edge['target'], edge['kind']):
                same(path, pair[0][0], 'selected pair published under wrong source file')
                occurrences.append({'repo': REPO, 'kind': edge['kind'], 'ids': ids,
                    'pair': [pair[0], edge['kind'], pair[2]], 'site': [edge['line'], edge['column']],
                    'provenance': edge['provenance'], 'metadata': edge['metadata']})
    same(published, inputs, 'published source hash inventory mismatch')
    # Also retain the actual raw cache, including ordinary same-pair evidence
    # if present. Never filter to synthesizedBy or to a positive qualifier.
    raw_files = {}
    for _, _, data in tables['raw_cache']:
        payload = json.loads(data)
        need(payload['path'] not in raw_files, 'duplicate cache file observation')
        raw_files[payload['path']] = payload['contentHash']
        for edge in payload['edges']:
            if selected(edge['source'], edge['target'], edge['kind']):
                raw_occurrences.append(edge)
    same(raw_files, inputs, 'raw cache source hash inventory mismatch')
    need(not raw_occurrences, 'unexpected raw extractor same-pair relationship')
    relational = [{'repo': row[0], 'kind': row[3], 'ids': row[1:3], 'site': row[4:6], 'provenance': row[6]}
                  for row in tables['edge'] if selected(row[1], row[2], row[3])]
    virtual = [{'repo': row[0], 'ids': row[1:3], 'site': row[3:5]} for row in tables['virtual_site'] if row[1:3] == ids]
    direct = [row for row in tables['direct_call_site'] if row[1:3] == ids]
    for row in tables['edge']:
        need(row[1] in by_id and row[2] in by_id, 'unpublished relational endpoint')
    return {'inputs': inputs, 'published_inputs': published, 'revision': revision,
            'qualification_revision': publications[0][1], 'nodes': nodes,
            'compiler_nodes': [row for row in tables['node'] if row[7] is not None],
            'compiler_refs': [row for row in tables['ref'] if row[5] is not None],
            'occurrences': occurrences, 'relational': relational, 'virtual_sites': virtual,
            'direct_sites': direct, 'audit': {'tables': tables, 'raw_pair_occurrences': raw_occurrences}}, ids


def projected_walk(reply, tool, root, pair_ids, snapshot):
    """Validate complete response identity; retain every selected calls row."""
    by_id = {n['id']: n['natural'] for n in snapshot['nodes']}
    if tool == 'callGraph':
        same(reply['repo'], REPO, 'foreign SDK repository')
        result = reply['result']; partial = reply['partial']
        same(result['roots'], [root], 'SDK root mismatch')
        nodes = result['nodes']
        extract = lambda edge: [edge['source'], edge['target']]
    else:
        # Public CLI reports truncation, not an SDK-style partial flag. Do not
        # infer SDK completeness from CLI; the separate SDK result is mandatory.
        result = reply; partial = reply.get('partial', False)
        same(result['root']['id'], root, 'CLI root mismatch')
        same(result['root']['repo'], REPO, 'foreign CLI root')
        same(natural(result['root']), by_id[root], 'CLI root location mismatch')
        nodes = result['nodes'] + [result['root']]
        extract = lambda edge: [edge['from']['id'], edge['to']['id']]
    same(reply['revision'], snapshot['revision'], 'public revision mismatch')
    same(result['truncated'], False, 'truncated public result')
    same(partial, False, 'partial public result')
    published = set()
    for node in nodes:
        nid = node['id']
        need(nid in by_id, 'unknown public node ID')
        same(natural(node), by_id[nid], 'public endpoint location mismatch')
        if tool != 'callGraph':
            same(node['repo'], REPO, 'foreign CLI node')
        published.add(nid)
    need(root in published, 'root absent from public node inventory')
    matches = []
    for edge in result['edges']:
        ids = extract(edge)
        need(all(n in published for n in ids), 'unpublished public relationship')
        if tool != 'callGraph':
            for k in ('from', 'to'):
                same(edge[k]['repo'], REPO, 'foreign CLI relationship')
        if ids == pair_ids:
            matches.append({'repo': REPO, 'kind': edge['kind'], 'ids': ids, 'site': [edge.get('line'), edge.get('column')],
                            'provenance': edge['provenance'], 'semantics': edge.get('semantics')})
    return {'tool': tool, 'repo': REPO, 'root': root, 'root_natural': by_id[root], 'revision': reply['revision'], 'truncated': result['truncated'],
            'partial': partial, 'occurrences': matches}


def interface_observation(db, files, pair, call, sdk):
    snapshot, ids = sqlite_observation(db, hashes(files), pair)
    snapshot['walks'] = []
    snapshot['audit']['walk_replies'] = []
    for tool, root in [('callees', ids[0]), ('callers', ids[1]), ('impact', ids[1]), ('callGraph', ids[0])]:
        if tool == 'callGraph':
            reply = sdk(root)
        else:
            opts = ('--depth', '1') if tool == 'impact' else ('--limit', '64')
            reply = call(tool, root, *opts)
        snapshot['audit']['walk_replies'].append({'tool': tool, 'response': reply})
        snapshot['walks'].append(projected_walk(reply, tool, root, ids, snapshot))
    # Exact declaration-ownership and supporting source links are counted
    # independently of the interface-pair relation. Keep all occurrences.
    links = [
        ([['service/UserService.java', 'interface', 'UserService', 2, 2], 'contains', pair[0]], True),
        ([['service/impl/UserServiceImpl.java', 'class', 'UserServiceImpl', 3, 6], 'contains', pair[2]], True),
        ([pair[2], 'overrides', pair[0]], None),
        ([['bo/UserBO.java', 'method', 'toLogin2', 7, 7], 'calls', pair[0]], True),
        ([['action/UserAction.java', 'method', 'toLogin2', 7, 7], 'calls', ['bo/UserBO.java', 'method', 'toLogin2', 7, 7]], True),
    ]
    snapshot['supporting'] = []
    edge_rows = snapshot['audit']['tables']['edge']
    for link, _ in links:
        a, b = [select_identity(snapshot['nodes'], link[i]) for i in (0, 2)]
        raw = [row for row in edge_rows if row[1:4] == [a, b, link[1]]]
        # Impact exposes the cross-file ordinary caller/override; containment
        # ownership is explicitly checked in the complete persisted inventory.
        public = None
        if link[1] != 'contains':
            answer = call('impact', b, '--depth', '1')
            snapshot['audit']['walk_replies'].append({'tool': 'impact-support', 'response': answer})
            projection = projected_walk(answer, 'impact', b, [a, b], snapshot)
            public = projection['occurrences']
        snapshot['supporting'].append({'pair': link, 'rows': raw, 'public': public})
    # The interface identifier coordinate is verified from the exact selected
    # source bytes rather than inferred from the relation's metadata.
    line = files[pair[0][0]].splitlines()[1].encode('utf-16-le')
    text = line[2*36:2*(36+len(pair[0][2]))].decode('utf-16-le')
    same(text, pair[0][2], 'interface declaration lexeme/site mismatch')
    snapshot['source_lexeme'] = {'path': pair[0][0], 'site': [2, 36], 'text': text}
    return snapshot


def variants(base, plan):
    same(hashes(base), plan['inputs'], 'literal flattened source changed')
    result = {}
    for spec in plan['variants']:
        files = dict(base)
        for path, old, new in spec['edits']:
            need(files[path].count(old) == 1 and isinstance(new, str), 'changed exact control edit')
            files[path] = files[path].replace(old, new)
        same(hashes(files), spec['inputs'], 'variant source changed')
        result[spec['name']] = files
    result['restored'] = dict(base)
    return result


def run_interface(cli, graph, upstream, selector, node, invoke, work_parent):
    """Actual source-only observer. `invoke(argv, cwd, env, stdin)` returns bytes.

    Caller must provide strict owned executor and independently bind raw/legacy
    reports plus exact build/source identities. This function performs no final
    v2 adjudication; its result can be passed to the pure rule checker.
    """
    cli, graph, upstream, selector, node = (Path(p).resolve() for p in (cli, graph, upstream, selector, node))
    suite = upstream / '__tests__/frameworks-integration.test.ts'
    plan = interface_plan(); pair = plan['omissions'][0]['pair']
    subject = {'binary_sha256': digest(cli), 'graph_sha256': digest(graph),
               'suite_sha256': digest(suite), 'selector_sha256': digest(selector)}
    same(subject['suite_sha256'], INTERFACE_SUITE_SHA, 'unexpected upstream suite bytes')
    same(subject['selector_sha256'], SELECTOR_SHA, 'unexpected selector bytes')
    node_sha = digest(node)
    report = {'subject': subject, 'node_sha256': node_sha, 'snapshots': {}}
    with tempfile.TemporaryDirectory(prefix='p131-interface-', dir=work_parent) as tmp:
        work = Path(tmp); home = work / 'home'; home.mkdir(); src = work / 'src'; src.mkdir()
        env = {'PATH': '/usr/bin:/bin', 'HOME': str(home), 'XDG_CONFIG_HOME': str(home), 'NO_COLOR': '1',
               'LLVM_PROFILE_FILE': '/dev/null', 'SPANNERCG_NO_UPDATE_CHECK': '1', 'DO_NOT_TRACK': '1',
               'SPANNERCG_NO_WATCHDOG': '1', 'SPANNERCG_NO_DAEMON': '1', 'SPANNERCG_KERNEL': '0',
               'SPANNERCG_NO_WATCH': '1', 'SPANNERCG_WORKERS': '1'}
        def command(*args, stdin=None):
            return invoke([str(a) for a in args], work, env, stdin)
        def fence_reference():
            same(command('git', '-C', upstream, 'rev-parse', 'HEAD').decode().strip(), PIN, 'reference revision changed')
            command('git', '-C', upstream, 'diff', '--quiet', 'HEAD', '--')
        fence_reference()
        samples = json.loads(command(node, selector, upstream, '--framework-integration'))
        selected = [s for s in samples if (s['suite'], s['test']) == (plan['suite'], plan['test'])]
        need(len(selected) == 1, 'literal selector identity mismatch')
        filesets = variants(selected[0]['files'], plan)
        warm = work / 'warm.db'
        def fence_source(files):
            same({str(p.relative_to(src)): digest(p) for p in src.rglob('*') if p.is_file()},
                 hashes(files), 'staged source inventory mismatch')
        def write(files):
            # Exact reviewed path inventory only, under fresh owned directory.
            for path, body in files.items():
                dest = src / path; dest.parent.mkdir(parents=True, exist_ok=True); dest.write_bytes(body.encode())
            fence_source(files)
        def query(db, *args):
            return json.loads(command(cli, '--db', db, '--repo', REPO, '--json', *args))
        def observe(db, files):
            return interface_observation(db, files, pair, lambda *args: query(db, *args),
                lambda root: json.loads(command(graph, 'callGraph', db, REPO, stdin=json.dumps({'id': root, 'depth': 1}).encode())))
        prior_revision = None
        literal_revision = None
        for name, files in filesets.items():
            write(files)
            pinned = None
            if name == 'literal':
                publish = query(warm, 'index', src)
            else:
                with closing(sqlite3.connect(warm.resolve().as_uri() + '?mode=ro', uri=True)) as reader:
                    reader.execute('BEGIN')
                    old_view = pinned_observation(reader)
                    same(old_view['repo'], [[REPO, prior_revision]], 'unexpected pinned predecessor')
                    publish = query(warm, 'sync', src)
                    kept_view = pinned_observation(reader)
                    same(kept_view, old_view, 'pinned predecessor changed during sync')
                    pinned = {'revision': prior_revision, 'before': old_view, 'after': kept_view}
            same(publish['published'], True, 'expected source change was not published')
            before = observe(warm, files)
            same(publish['revision'], before['revision'], 'index result revision mismatch')
            need(before['revision'] != prior_revision, 'source edit reused preceding revision')
            prior_revision = before['revision']
            if name == 'literal':
                literal_revision = prior_revision
            if name == 'restored':
                same(prior_revision, literal_revision, 'restored source revision differs')
            fresh = work / (name + '.db')
            ref = query(fresh, 'index', src)
            same(ref['revision'], before['revision'], 'fresh revision mismatch')
            fresh_snapshot = observe(fresh, files)
            # Includes full SQLite raw/published data and every CLI/SDK reply;
            # no equality by counts or by selected positive metadata alone.
            before['warm_fresh_equal'] = key(before) == key(fresh_snapshot)
            no_op = query(warm, 'sync', src)
            after = observe(warm, files)
            before['no_op'] = (no_op['published'] is False and no_op['extracted'] == 0 and
                               no_op['revision'] == before['revision'] and
                               key(after) == key({k: v for k, v in before.items() if k != 'warm_fresh_equal'}))
            fence_source(files)
            before['audit']['lifecycle'] = {'publish': publish, 'fresh': ref, 'no_op': no_op,
                'fresh_observation_sha256': sha256(key(fresh_snapshot).encode()).hexdigest(),
                'after_no_op_observation_sha256': sha256(key(after).encode()).hexdigest(),
                'pinned_predecessor': pinned}
            report['snapshots'][name] = before
        fence_reference()
        same(digest(node), node_sha, 'selector runtime changed')
        same({key: digest(path) for key, path in [('binary_sha256', cli), ('graph_sha256', graph),
                  ('suite_sha256', suite), ('selector_sha256', selector)]}, subject, 'subject changed during run')
    return report
