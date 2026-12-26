"""Pure response/SQLite parser unit fixtures, not native evidence."""
import copy
import json
from pathlib import Path
import sqlite3
import tempfile
import unittest

import observe_source_truth_v2 as observer

PAIR = [['service/UserService.java', 'method', 'toLogin', 2, 2], 'calls',
        ['service/impl/UserServiceImpl.java', 'method', 'toLogin', 5, 5]]
IDS = ['src', 'dst']
REVISION = 'unit-revision'


def node_payload(endpoint, node_id):
    return dict(zip(('filePath', 'kind', 'name', 'startLine', 'endLine'), endpoint), id=node_id, scipSymbol=None)


def projection_unit():
    nodes = [node_payload(endpoint, node_id) for endpoint, node_id in zip((PAIR[0], PAIR[2]), IDS)]
    snapshot = {'nodes': [{'id': node['id'], 'natural': observer.natural(node)} for node in nodes], 'revision': REVISION}
    edge = {'kind': 'calls', 'provenance': 'heuristic', 'line': 2, 'column': 36, 'semantics': 'possible-virtual'}
    cli_nodes = [{**node, 'repo': observer.REPO} for node in nodes]
    cli_edge = {**edge, 'from': {'id': 'src', 'repo': observer.REPO}, 'to': {'id': 'dst', 'repo': observer.REPO}}
    cli = {'revision': REVISION, 'root': cli_nodes[0], 'nodes': cli_nodes, 'truncated': False, 'edges': [cli_edge]}
    sdk = {'repo': observer.REPO, 'revision': REVISION, 'partial': False,
           'result': {'roots': ['src'], 'nodes': nodes, 'truncated': False, 'edges': [{**edge, 'source': 'src', 'target': 'dst'}]}}
    return snapshot, cli, sdk


class ObserverUnitTests(unittest.TestCase):
    def test_walk_preserves_duplicates_and_wrong_kind(self):
        snapshot, cli, sdk = projection_unit()
        for tool, reply, edges in [('callees', cli, cli['edges']), ('callGraph', sdk, sdk['result']['edges'])]:
            edges.append({**edges[0], 'semantics': None, 'kind': 'references'})
            result = observer.projected_walk(reply, tool, 'src', IDS, snapshot)
            self.assertEqual(len(result['occurrences']), 2)
            self.assertEqual([x['kind'] for x in result['occurrences']], ['calls', 'references'])
            self.assertEqual(result['root_natural'], PAIR[0])

    def test_walk_rejects_bad_public_roots_and_authority(self):
        for tool, index, change in [
            ('callees', 1, lambda r: r['root'].update(repo='other')),
            ('callees', 1, lambda r: r['edges'][0]['from'].update(repo='other')),
            ('callees', 1, lambda r: r['edges'][0]['to'].update(id='unknown')),
            ('callees', 1, lambda r: r.update(revision='other')),
            ('callees', 1, lambda r: r.update(truncated=True)),
            ('callGraph', 2, lambda r: r['result'].update(roots=['dst'])),
            ('callGraph', 2, lambda r: r.update(partial=True)),
            ('callGraph', 2, lambda r: r['result']['nodes'][0].update(startLine=1)),
        ]:
            with self.subTest(tool=tool, change=change):
                values = projection_unit(); reply = values[index]; change(reply)
                with self.assertRaises(ValueError):
                    observer.projected_walk(reply, tool, 'src', IDS, values[0])

    def test_read_only_sqlite_census_retains_unqualified_rows(self):
        with tempfile.TemporaryDirectory() as work:
            db = Path(work) / 'unit.db'
            hashes = {PAIR[0][0]: 'a'*64, PAIR[2][0]: 'b'*64}
            metadata = {'runtimeVerified': False}
            edge = {'source': 'src', 'target': 'dst', 'kind': 'calls', 'line': 2, 'column': 36,
                    'provenance': 'heuristic', 'metadata': metadata}
            with sqlite3.connect(db) as conn:
                conn.executescript('''
                  CREATE TABLE repo(id,revision); CREATE TABLE file(repo,path,data,source);
                  CREATE TABLE node(repo,id,path,kind,name,start_line,end_line,scip,data);
                  CREATE TABLE edge(repo,src,dst,kind,line,col,provenance);
                  CREATE TABLE ref(repo,src,kind,line,col,scip);
                  CREATE TABLE raw_cache(repo,key,data);
                  CREATE TABLE virtual_site(repo,src,dst,line,col);
                  CREATE TABLE direct_call_site(repo,src,dst,line,col,certified);
                  CREATE TABLE qualified_call_publication(repo,revision);
                ''')
                conn.execute('INSERT INTO repo VALUES(?,?)', (observer.REPO, REVISION))
                conn.execute('INSERT INTO qualified_call_publication VALUES(?,?)', (observer.REPO, REVISION))
                for endpoint, node_id in zip((PAIR[0], PAIR[2]), IDS):
                    node = node_payload(endpoint, node_id)
                    conn.execute('INSERT INTO node VALUES(?,?,?,?,?,?,?,?,?)', (observer.REPO, node_id, *endpoint, None, json.dumps(node)))
                    data = {'path': endpoint[0], 'contentHash': hashes[endpoint[0]], 'nodes': [node], 'edges': []}
                    conn.execute('INSERT INTO raw_cache VALUES(?,?,?)', (observer.REPO, node_id, json.dumps(data)))
                    if node_id == 'src':
                        data['edges'] = [edge, {**edge, 'kind': 'references', 'metadata': {}}]
                    conn.execute('INSERT INTO file VALUES(?,?,?,NULL)', (observer.REPO, endpoint[0], json.dumps(data)))
                conn.executemany('INSERT INTO edge VALUES(?,?,?,?,?,?,?)', [(observer.REPO, 'src', 'dst', k, 2, 36, 'heuristic') for k in ('calls', 'references')])
                conn.execute('INSERT INTO virtual_site VALUES(?,?,?,?,?)', (observer.REPO, 'src', 'dst', 2, 36))
                conn.execute('INSERT INTO direct_call_site VALUES(?,?,?,?,?,?)', (observer.REPO, 'src', 'dst', 2, 99, 0))
            before = db.read_bytes()
            obs, ids = observer.sqlite_observation(db, hashes, PAIR)
            self.assertEqual(ids, IDS)
            self.assertEqual([e['kind'] for e in obs['occurrences']], ['calls', 'references'])
            self.assertEqual(len(obs['direct_sites']), 1)
            self.assertEqual(len(obs['relational']), 2)
            self.assertEqual(before, db.read_bytes())


if __name__ == '__main__':
    unittest.main()
