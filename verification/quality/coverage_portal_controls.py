"""Fixed real portal operational receipt contracts; no synthetic outcomes."""
from collections import Counter
import re

PORTAL_INITIAL = {'application.yml': 'c4b80fe786c7b196b285ab5b9c6ef9b85d3112ffe6557adb2c499e5bb9241597',
 'callers.ts': 'b46aa32c5ec75a0e49675b79a1b63bef22ae15237197f58a11d9ccd3258cb6b0',
 'deps/second.ts': 'b7b780630c90720c6d68fd9929921cdabb6455d179c95c5c5af55e1999316cb5',
 'first.ts': '4f538cea74a3b0f3f0ba97c2cf8ed38624162d12a71f9d14ee1e653c16d907b0',
 'large.ts': '83bc71b555ed9313d41eb5f41d23c7637ca0663f12365bbb29d44ae5ad4bf134',
 'model.ts': 'e50bcb7dcdadc2b691e49edee8a5e5fdc91b805c6966411f6476c2a2e67ac83e',
 'roots.ts': '5e36d9ab0814619e67f959cd254d9c2ec2586d885962d41d1de155c65d16b030',
 'type-use.ts': '9c9117878be0532bfb09198f801077fdda39f0987a0c3a8200d336f71ea324a6',
 'wide.ts': 'f25839ce7869cde59040988b578b5398a7702a8549f2af5e9c262ea191fac1bc'}

PORTAL_FINAL = {'application.yml': 'c4b80fe786c7b196b285ab5b9c6ef9b85d3112ffe6557adb2c499e5bb9241597',
 'callers.ts': 'b46aa32c5ec75a0e49675b79a1b63bef22ae15237197f58a11d9ccd3258cb6b0',
 'deps/second.ts': 'b7b780630c90720c6d68fd9929921cdabb6455d179c95c5c5af55e1999316cb5',
 'first.ts': 'fd4b6a257b2dc0fafcb0b1e9b56f90bcdcbcf56b54a74defe3e0810c629bd825',
 'large.ts': '83bc71b555ed9313d41eb5f41d23c7637ca0663f12365bbb29d44ae5ad4bf134',
 'model.ts': 'e50bcb7dcdadc2b691e49edee8a5e5fdc91b805c6966411f6476c2a2e67ac83e',
 'roots.ts': '5e36d9ab0814619e67f959cd254d9c2ec2586d885962d41d1de155c65d16b030',
 'type-use.ts': '9c9117878be0532bfb09198f801077fdda39f0987a0c3a8200d336f71ea324a6',
 'wide.ts': 'f25839ce7869cde59040988b578b5398a7702a8549f2af5e9c262ea191fac1bc'}

PORTAL_FOREIGN = {'first.ts': 'e3f05ac3a0d98dd0306d8dba6c8445c566e3fa65a7c43ca835afc108283d9331',
 'foreign.ts': '9297dea94830017f7ef2481bd1e415d569c5bd6d6d768d0359a624a0b12fcd31'}

USES_INITIAL = {'application.yml': '451c35df35118609fc745b6997cd89e4ddcfc4eb4bf903519dae4d87f7b4d7d6',
 'dict.ts': 'c8ea4a2e3d14f0728b5a5c2026d453ca2eaf876d6aa75a1b75f547db72688235',
 'other.ts': '131ee5eb4b1e211a83a5bb4cf30b35a1a5d689a3a58ecb323e1ad146e8ec1876',
 'u00.ts': 'dd393867c5343ae452044bff3b05d2af7052da56ceb268c2d2d439ce440501e7',
 'u01.ts': '1831935fb621b00926a028111de7f59101442ce31c618b6baf4abb8630ccb80d',
 'u02.ts': '48973f67568c88572f0bc2f40470bf7b33eacc7c92215e9d27011fc67b50047e',
 'u03.ts': '236555db1c8b019ee8acc65996d44a4211f01bce7b53dc2ed1d0858d4ca36174',
 'u04.ts': '74b993611dd2b05558b75918caac896bf69694b31406adbabf250768ded74aef',
 'u05.ts': '73750c2bcd9333e26ca06bc30ad74193fae635864d5f962764bff15e6f6d0b5d',
 'u06.ts': '002635612920cffeacd7152a76d28a7c01909a31aa3361b43d73073fa2573622',
 'u07.ts': 'c6c10251eed81149fb8ee94fc255fe9ed8a173c0e7c8ad300764c98b786b3f3f',
 'u08.ts': 'abefa0128eb3401556966c129d527db35a2157c260bf07f609a8aa2f17e8e746',
 'u09.ts': '00932b6e4734a30b19fc69d5377ab4afe5369463af47cdb7ba3375f61b1be025',
 'u10.ts': '73f130de65a9e2a2ec42ed40f6e8617361baf3063b813095b85e62e577c38a96',
 'u11.ts': '5e7880c86660cf4f0e0d3f612424ba3e00964f5d2b835cfc8587b437bfa1e8ed',
 'u12.ts': '8bfebc3189cf5febc7700fd6c7843cd7804b3e1ba73bb3adc3fda9e8eaab7cd2',
 'u13.ts': '0f50e54c6f4fbc39e864a6f5c56432549220082ddb6917e260d61bb7b5dc5ed1',
 'u14.ts': 'dc3454433168194616719d4a604ca5f285031ed1ef8425101791a388fa498d5c'}

USES_FINAL = {'application.yml': '451c35df35118609fc745b6997cd89e4ddcfc4eb4bf903519dae4d87f7b4d7d6',
 'dict.ts': '43c891d581f24f360fd0b916c3fed4d4a55ab270d780a848dff7f9619852bc35',
 'large.ts': '535ed4355e72650624d0482ca0fc022fac4028eade1859d7c6d2994f8c28631e',
 'other.ts': '131ee5eb4b1e211a83a5bb4cf30b35a1a5d689a3a58ecb323e1ad146e8ec1876',
 'twin.ts': '025f57f2a8e27c00b69644e9236a01cb1bc81d55ab9e8116787703604ab5d8a7',
 'u00.ts': 'dd393867c5343ae452044bff3b05d2af7052da56ceb268c2d2d439ce440501e7',
 'u01.ts': '1831935fb621b00926a028111de7f59101442ce31c618b6baf4abb8630ccb80d',
 'u02.ts': '48973f67568c88572f0bc2f40470bf7b33eacc7c92215e9d27011fc67b50047e',
 'u03.ts': '236555db1c8b019ee8acc65996d44a4211f01bce7b53dc2ed1d0858d4ca36174',
 'u04.ts': '74b993611dd2b05558b75918caac896bf69694b31406adbabf250768ded74aef',
 'u05.ts': '73750c2bcd9333e26ca06bc30ad74193fae635864d5f962764bff15e6f6d0b5d',
 'u06.ts': '002635612920cffeacd7152a76d28a7c01909a31aa3361b43d73073fa2573622',
 'u07.ts': 'c6c10251eed81149fb8ee94fc255fe9ed8a173c0e7c8ad300764c98b786b3f3f',
 'u08.ts': 'abefa0128eb3401556966c129d527db35a2157c260bf07f609a8aa2f17e8e746',
 'u09.ts': '00932b6e4734a30b19fc69d5377ab4afe5369463af47cdb7ba3375f61b1be025',
 'u10.ts': '73f130de65a9e2a2ec42ed40f6e8617361baf3063b813095b85e62e577c38a96',
 'u11.ts': '5e7880c86660cf4f0e0d3f612424ba3e00964f5d2b835cfc8587b437bfa1e8ed',
 'u12.ts': '8bfebc3189cf5febc7700fd6c7843cd7804b3e1ba73bb3adc3fda9e8eaab7cd2',
 'u13.ts': '0f50e54c6f4fbc39e864a6f5c56432549220082ddb6917e260d61bb7b5dc5ed1',
 'u14.ts': 'dc3454433168194616719d4a604ca5f285031ed1ef8425101791a388fa498d5c'}

PORTAL_CHECKS = ('saved: graph dispatchItem  secure JSON headers',
 'saved CLI graph matches real HTTP snapshot',
 'saved exact duplicate targets remain separate',
 'saved same caller two actual sites, recursion retained',
 'saved homonym resolution belongs to correct definition',
 'saved exact revision bound node ID expansion',
 'saved missing pin',
 'saved wrong pin',
 'saved id not name',
 'saved independently materialized firstCaller via MCP',
 'saved no new default MCP grant from portal',
 'saved: graph Payload  secure JSON headers',
 'saved type root not promoted to callable',
 'saved: suggest dispatchI  secure JSON headers',
 'saved actual same-name prefix metadata',
 'saved: viewer dispatchItem file secure JSON headers',
 'saved viewer matches retained/no-retained source state',
 'saved: viewer token file secure JSON headers',
 'saved protected source never disclosed',
 'saved: viewer tooBig file secure JSON headers',
 'saved over-limit and absent retention distinct',
 'saved: graph nevermatchesanything  secure JSON headers',
 'saved missing declaration no fabricated result',
 'saved: graph bounded  secure JSON headers',
 'saved 40 callers partial after 24 sites',
 'saved: graph sameRoot  secure JSON headers',
 'saved distinct root cap honest',
 'saved: hint   secure JSON headers',
 'saved scoped hint real name equals local helper',
 'metadata: graph dispatchItem  secure JSON headers',
 'metadata CLI graph matches real HTTP snapshot',
 'metadata exact duplicate targets remain separate',
 'metadata same caller two actual sites, recursion retained',
 'metadata homonym resolution belongs to correct definition',
 'metadata exact revision bound node ID expansion',
 'metadata missing pin',
 'metadata wrong pin',
 'metadata id not name',
 'metadata independently materialized firstCaller via MCP',
 'metadata no new default MCP grant from portal',
 'metadata: graph Payload  secure JSON headers',
 'metadata type root not promoted to callable',
 'metadata: suggest dispatchI  secure JSON headers',
 'metadata actual same-name prefix metadata',
 'metadata: viewer dispatchItem file secure JSON headers',
 'metadata viewer matches retained/no-retained source state',
 'metadata: viewer token file secure JSON headers',
 'metadata protected source never disclosed',
 'metadata: viewer tooBig file secure JSON headers',
 'metadata over-limit and absent retention distinct',
 'metadata: graph nevermatchesanything  secure JSON headers',
 'metadata missing declaration no fabricated result',
 'metadata: graph bounded  secure JSON headers',
 'metadata 40 callers partial after 24 sites',
 'metadata: graph sameRoot  secure JSON headers',
 'metadata distinct root cap honest',
 'metadata: hint   secure JSON headers',
 'metadata scoped hint real name equals local helper',
 'other: graph foreignMarker  secure JSON headers',
 'foreign exact id refused in saved repo',
 'no dashboard auth',
 'wrong token',
 'invalid origin',
 'missing repo',
 'bad repo',
 'empty query',
 'arbitrary path',
 'bad file and mode',
 'offset not accepted in graph',
 'not explicit JSON',
 'unknown field denied',
 'duplicate dashboard credential rejected',
 'duplicate query key denied',
 'unknown HTTP route remains unserved',
 'old HTML dashboard still local read-only page',
 'saved: viewer dispatchItem file,revision secure JSON headers',
 'dirty checkout does not replace retained body',
 'stale page pin rejected after real sync',
 'saved: graph dispatchItem revision secure JSON headers',
 'after sync removed name not grouped with surviving definition',
 'binary unchanged')

USES_CHECKS = ('page1 HTTP JSON = CLI',
 'page1 bounded + private',
 'definition first + lexical vs call',
 'page2 HTTP JSON = CLI',
 'page2 bounded + private',
 'stable disjoint page',
 'word-bounded case-variant fallback',
 'bounded suggestion and file viewer',
 'missing vs empty stored',
 'protected file cannot disclose value',
 'deny unsupported path 10',
 'deny unsupported path 11',
 'deny unsupported path 12',
 'deny unsupported path 13',
 'deny unsupported path 14',
 'deny unsupported path 15',
 'actual HTML component escapes code',
 'reject absent/wrong bearer',
 'deny Origin and unknown scope',
 'malformed params no echo',
 'stale pin rejected on both surfaces',
 'new equal-size revision HTTP JSON = CLI',
 'new equal-size revision bounded + private',
 'fresh after edit',
 'ambiguous name HTTP JSON = CLI',
 'ambiguous name bounded + private',
 'distinct roots explicit',
 'bounded large source HTTP JSON = CLI',
 'bounded large source bounded + private',
 'over-size disposition',
 'unknown HTTP JSON = CLI',
 'unknown bounded + private',
 'unknown symbol not source missing',
 'snapshot viewer does not read current file',
 'no retention HTTP JSON = CLI',
 'no retention bounded + private',
 'source missing explicit',
 'no-retention viewer',
 'no new default MCP grant',
 'same actual binary at exit')

PORTAL_RESPONSE_NAMES = frozenset(('saved', 'metadata'))
USES_RESPONSE_NAMES = frozenset((
    'page1', 'page2', 'new equal-size revision', 'ambiguous name',
    'bounded large source', 'unknown', 'no retention',
))
PROCESS_COUNTS = {
    'portal-navigation': {'cli': 15, 'http': 1, 'mcp': 2},
    'symbol-uses': {'cli': 30, 'http': 1, 'mcp': 1},
}
REFUSALS = {'portal-navigation': 0, 'symbol-uses': 7}
PORTAL_NAMES = frozenset(PORTAL_CHECKS)
USES_NAMES = frozenset(USES_CHECKS)


def need(ok, message):
    if not ok:
        raise ValueError(message)


def revision(value):
    return isinstance(value, str) and 0 < len(value) <= 256 and value.startswith('cg1-ast:')


def check_processes(label, processes):
    need(isinstance(processes, list) and len(processes) == sum(PROCESS_COUNTS[label].values()),
         'wrong direct portal process count')
    seen = set()
    roles = Counter()
    refusals = 0
    for row in processes:
        need(isinstance(row, dict) and set(row) == {'pid', 'role', 'rc'}, 'wrong process receipt shape')
        pid, role, rc = row['pid'], row['role'], row['rc']
        need(type(pid) is int and pid > 0 and pid not in seen
             and isinstance(role, str) and role in PROCESS_COUNTS[label]
             and type(rc) is int and rc in (0, 1) and (role == 'cli' or rc == 0),
             'unqualified or duplicate direct portal process')
        seen.add(pid)
        roles[role] += 1
        refusals += role == 'cli' and rc != 0
    need(dict(roles) == PROCESS_COUNTS[label] and refusals == REFUSALS[label],
         'wrong direct portal role or refusal roster')
    return processes


def check_profile_roster(label, processes, names):
    # The existing shared LLVM pattern is label-%m-%p.profraw. A missing
    # HTTP/MCP or CLI profile cannot be silently replaced by another process.
    expected = {p['pid'] for p in check_processes(label, processes)}
    found = set()
    need(len(names) == len(expected), 'wrong portal profile count')
    for name in names:
        match = re.fullmatch(re.escape(label) + r'-[0-9]+_[0-9]+-([1-9][0-9]*)\.profraw', name)
        need(match is not None, 'wrong portal profile name')
        pid = int(match[1])
        need(pid not in found and pid in expected, 'duplicate or foreign portal profile process')
        found.add(pid)
    need(found == expected, 'missing exact portal process profile')


def validate(label, doc, sha, input_sha, relative, support):
    need(isinstance(doc, dict), 'wrong portal receipt type')
    need(doc.get('binary_sha256') == sha, 'foreign portal binary')
    if label == 'portal-navigation':
        need(set(doc) == {'binary_sha256', 'harness_sha256', 'fixture_sha256',
             'fixture_sha256_after', 'foreign_fixture_sha256', 'processes',
             'checks', 'witness', 'scope'}, 'wrong portal-navigation receipt fields')
        need(doc['harness_sha256'] == {relative.removeprefix('verification/'): input_sha[relative],
             support.removeprefix('verification/'): input_sha[support]}, 'foreign portal harness')
        need(doc['fixture_sha256'] == PORTAL_INITIAL and doc['fixture_sha256_after'] == PORTAL_FINAL
             and doc['foreign_fixture_sha256'] == PORTAL_FOREIGN, 'changed portal fixture evidence')
        need(isinstance(doc['scope'], str) and doc['scope'] ==
             'Actual same-archive scoped CLI, HTTP and MCP navigation observations. Not fake collector API or upstream GUI parity.',
             'wrong portal scope')
        witness = doc['witness']
        need(isinstance(witness, dict) and set(witness) == PORTAL_RESPONSE_NAMES, 'wrong portal witness roster')
        labels = set(PORTAL_NAMES)
        expansion_ids = {}
        for repo, item in witness.items():
            need(isinstance(item, dict) and set(item) == {'graph','hint','wideGroups','revision'}
                 and revision(item['revision']) and type(item['wideGroups']) is int
                 and 0 < item['wideGroups'] <= 24, 'invalid portal witness')
            graph = item['graph']
            need(isinstance(graph, dict) and graph.get('repo') == repo
                 and graph.get('revision') == item['revision']
                 and isinstance(graph.get('revisions'), dict)
                 and graph['revisions'].get(repo) == item['revision']
                 and isinstance(graph.get('groups'), list), 'foreign portal graph witness')
            roots = [g.get('root') for g in graph['groups'] if isinstance(g, dict)]
            need(len(roots) == 2 and all(isinstance(r, dict) and isinstance(r.get('filePath'), str) for r in roots), 'wrong portal root roster')
            named = {r.get('filePath'):r for r in roots}
            need(set(named) == {'first.ts','deps/second.ts'} and all(r.get('name') == 'dispatchItem'
                 and isinstance(r.get('id'), str) and re.fullmatch(r'function:[0-9a-f]{32}',r['id'])
                 for r in roots) and len({r['id'] for r in roots}) == 2, 'invalid exact portal root witness')
            expansion_ids[repo] = named['first.ts']['id']
            labels.add(f"{repo}: expand {expansion_ids[repo]} revision secure JSON headers")
    elif label == 'symbol-uses':
        need(set(doc) == {'binary_sha256','verifier_sha256','client_sha256','fixture_sha256',
             'fixture_sha256_after','processes','runtime','checks','responses','pass'},
             'wrong symbol-uses receipt fields')
        need(doc['verifier_sha256'] == input_sha[relative] and doc['client_sha256'] == input_sha[support],
             'foreign symbol-uses harness')
        need(doc['fixture_sha256'] == USES_INITIAL and doc['fixture_sha256_after'] == USES_FINAL,
             'changed symbol-uses fixture evidence')
        need(doc['runtime'] == 'actual local CLI, loopback HTTP, default stdio inventory; not browser UI'
             and doc['pass'] is True, 'invalid symbol-uses scope or outcome')
        responses = doc['responses']
        need(isinstance(responses, dict) and set(responses) == USES_RESPONSE_NAMES,
             'wrong symbol-uses response roster')
        for item in responses.values():
            need(isinstance(item, dict) and set(item) == {'revision','totalFiles','totalOccurrences',
                 'sourceUnavailable','truncated'} and revision(item['revision'])
                 and all(type(item[k]) is int and item[k] >= 0 for k in ('totalFiles','totalOccurrences'))
                 and all(type(item[k]) is bool for k in ('sourceUnavailable','truncated')),
                 'wrong symbol-uses response')
        labels = USES_NAMES
    else:
        raise ValueError('unknown portal operational cohort')
    evidence = doc['checks']
    need(isinstance(evidence, dict) and set(evidence) == labels
         and all(value is True for value in evidence.values()), 'wrong portal named assertion roster')
    processes = check_processes(label, doc['processes'])
    result = dict(assertions=len(evidence), receipt_binary_matches=True, receipt_sources_match=True,
                  observation_names=sorted(evidence), direct_processes=processes,
                  fixture_sha256=doc['fixture_sha256'], fixture_sha256_after=doc['fixture_sha256_after'])
    if label == 'portal-navigation':
        result.update(portal_expansion_ids=expansion_ids, foreign_fixture_sha256=doc['foreign_fixture_sha256'])
    return result


def check_summary(label, row):
    """Independently verify the report's concrete operational evidence."""
    need(row.get('exact_profile_process_roster') is True, 'operational portal profile roster absent')
    if label == 'portal-navigation':
        need(row.get('fixture_sha256') == PORTAL_INITIAL and row.get('fixture_sha256_after') == PORTAL_FINAL
             and row.get('foreign_fixture_sha256') == PORTAL_FOREIGN, 'operational portal fixture hashes differ')
        ids = row.get('portal_expansion_ids')
        need(isinstance(ids, dict) and set(ids) == PORTAL_RESPONSE_NAMES
             and all(isinstance(v, str) and re.fullmatch(r'function:[0-9a-f]{32}', v)
                     for v in ids.values()), 'operational portal expansion identity absent')
        names = PORTAL_NAMES | {f"{repo}: expand {ident} revision secure JSON headers"
                                for repo,ident in ids.items()}
    else:
        need(row.get('fixture_sha256') == USES_INITIAL and row.get('fixture_sha256_after') == USES_FINAL
             and 'foreign_fixture_sha256' not in row and 'portal_expansion_ids' not in row,
             'operational symbol-uses fixture hashes differ')
        names = USES_NAMES
    need(row.get('observation_names') == sorted(names), 'operational portal observation names differ')
    need(row.get('assertions') == len(names), 'operational portal assertion count differs')
    try:
        check_profile_roster(label, row.get('direct_processes'), [p['name'] for p in row['profiles']])
    except (ValueError, KeyError, TypeError) as exc:
        raise ValueError('invalid operational exact portal process/profile roster') from exc
    leader = row.get('leader_identity')
    if isinstance(leader, dict):
        need(all(p['pid'] not in (leader.get('pid'), leader.get('parent_pid'))
                 for p in row['direct_processes']), 'operational portal process has leader identity')
