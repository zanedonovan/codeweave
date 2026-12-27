"""Independent exact operational entrypoint receipt contract."""
import re
import tomllib

LABEL = 'cli-entrypoints'
DRIVER = 'verification/cli_entrypoints/public.py'
SUPPORT = (
    'verification/mcp_scope/ordered.py',
    'crates/cli/Cargo.toml',
    'verification/cli_entrypoints/owned.py',
    'verification/quality/coverage.py',
    'verification/quality/coverage_portal_controls.py',
    'verification/quality/coverage_cli_entrypoints.py',
)
SCOPE = 'Actual Linux-owned direct CLI and ordered MCP operations; not original parity.'
CHECKS = ('standalone version is the native release',
 'standalone -v is the native release',
 'standalone -version is the native release',
 'standalone --version is the native release',
 'standalone -V is the native release',
 'a trailing -v is never a version shortcut',
 'extra positional token cannot trigger standalone version',
 'version and malformed argv leave the clean working dir intact',
 'query names selected archive and repository',
 'query fails closed on a missing archive',
 'callers names selected archive and repository',
 'callers fails closed on a missing archive',
 'callees names selected archive and repository',
 'callees fails closed on a missing archive',
 'impact names selected archive and repository',
 'impact fails closed on a missing archive',
 'files names selected archive and repository',
 'files fails closed on a missing archive',
 'node names selected archive and repository',
 'node fails closed on a missing archive',
 'affected names selected archive and repository',
 'affected fails closed on a missing archive',
 'query reads selected repo without cwd graph',
 'callers reads selected repo without cwd graph',
 'callees reads selected repo without cwd graph',
 'impact reads selected repo without cwd graph',
 'files reads selected repo without cwd graph',
 'node reads selected repo without cwd graph',
 'affected reads selected repo without cwd graph',
 'before JSON stays unstyled even with FORCE_COLOR',
 'after JSON stays unstyled even with FORCE_COLOR',
 'implicit JSON stays unstyled even with FORCE_COLOR',
 'second selector resolves its own indexed declaration',
 'ambiguous two-repo archive does not select via cwd',
 'unpublished repo does not match by fallback',
 'literal -version query operand is not a version invocation',
 'default negotiated official server identity without requesting roots',
 'default roots capability gives no extra grants',
 'default root hints do not open a graph',
 'default explicit decoy path is denied, unlisted tools remain unavailable',
 'no-watch negotiated official server identity without requesting roots',
 'no-watch roots capability gives no extra grants',
 'no-watch root hints do not open a graph',
 'no-watch explicit decoy path is denied, unlisted tools remain unavailable',
 'bound negotiated official server identity without requesting roots',
 'bound roots capability gives no extra grants',
 'bound explicit graph survives decoy root',
 'bound explicit decoy path is denied, unlisted tools remain unavailable',
 'empty HOME and inactive cwd remain clean',
 'same measured executable throughout')

# Exact observed prior status by call ordinal; no guessed refusal code.
ROSTER = (('cli', 0),
 ('cli', 0),
 ('cli', 0),
 ('cli', 0),
 ('cli', 0),
 ('cli', 2),
 ('cli', 2),
 ('cli', 0),
 ('cli', 1),
 ('cli', 0),
 ('cli', 1),
 ('cli', 0),
 ('cli', 1),
 ('cli', 0),
 ('cli', 1),
 ('cli', 0),
 ('cli', 1),
 ('cli', 0),
 ('cli', 1),
 ('cli', 0),
 ('cli', 1),
 ('cli', 0),
 ('cli', 0),
 ('cli', 0),
 ('cli', 0),
 ('cli', 0),
 ('cli', 0),
 ('cli', 0),
 ('cli', 0),
 ('cli', 0),
 ('cli', 0),
 ('cli', 0),
 ('cli', 0),
 ('cli', 0),
 ('cli', 0),
 ('cli', 1),
 ('cli', 1),
 ('cli', 0),
 ('mcp', 0),
 ('mcp', 0),
 ('mcp', 0))

FIXTURES = {'project/a.ts': {'sha256': 'f5fcd29359ffb09b02a2c1ef52acd2c97702854a72573e197b170f6b5446ff09', 'bytes': 97},
 'decoy/b.ts': {'sha256': 'dde3de149120376ea2e622cfed1d2ec5e528ac79d26457166a89b2c9c0fc483c', 'bytes': 54}}
REQUEST_IDS = [11, None, 12, 13, 14, 15]
REPLY_IDS = [11, 12, 13, 14, 15]


def need(ok, message):
    if not ok:
        raise ValueError('operational cli-entrypoints: ' + message)


def package_version(root):
    version = tomllib.loads((root / 'crates/cli/Cargo.toml').read_text())['package']['version']
    need(isinstance(version, str) and bool(re.fullmatch(r'[0-9]+\.[0-9]+\.[0-9]+(?:[-+][A-Za-z0-9.+-]+)?', version)),
         'invalid package version')
    return version


def direct_processes(rows, leader=None):
    need(isinstance(rows, list) and len(rows) == len(ROSTER), 'wrong direct process count')
    pids = set()
    parents = set()
    for i, (row, (role, rc)) in enumerate(zip(rows, ROSTER)):
        need(isinstance(row, dict) and set(row) == {
            'index', 'pid', 'start_ticks', 'parent_pid', 'role', 'rc', 'owned_drain',
            'adopted', 'stdin_eof', 'stdout_eof', 'request_ids', 'reply_ids'
        }, 'wrong direct process fields')
        need(type(row['index']) is int and row['index'] == i and row['role'] == role
             and type(row['rc']) is int and row['rc'] == rc, 'direct role or exit code changed')
        need(all(type(row[k]) is int and row[k] > 0 for k in ('pid','parent_pid','start_ticks'))
             and row['pid'] != row['parent_pid'] and row['pid'] not in pids
             and row['owned_drain'] is True and row['adopted'] == []
             and row['stdin_eof'] is True and row['stdout_eof'] is True, 'unowned, duplicate or incomplete direct process')
        need(row['request_ids'] == (REQUEST_IDS if role == 'mcp' else [])
             and row['reply_ids'] == (REPLY_IDS if role == 'mcp' else [])
             and all(v is None or type(v) is int for v in row['request_ids'] + row['reply_ids']),
             'wrong ordered request/reply roster')
        pids.add(row['pid']); parents.add(row['parent_pid'])
    need(len(parents) == 1 and not (pids & parents), 'inconsistent direct owner identity')
    if leader is not None:
        need(isinstance(leader, dict) and parents == {leader.get('pid')}
             and leader.get('parent_pid') not in pids
             and all(row['start_ticks'] >= leader.get('start_ticks',0) for row in rows),
             'direct process not owned by exact control leader')
    return rows


def check_profile_roster(rows, names):
    expected = {p['pid'] for p in direct_processes(rows)}
    need(len(names) == len(expected), 'wrong direct profile count')
    found = set()
    for name in names:
        match = re.fullmatch(r'cli-entrypoints-[0-9]+_[0-9]+-([1-9][0-9]*)\.profraw', name)
        need(match is not None, 'wrong profile name')
        pid = int(match[1])
        need(pid in expected and pid not in found, 'foreign or duplicate direct profile PID')
        found.add(pid)
    need(found == expected, 'missing direct profile PID')


def validate(doc, sha, sources):
    need(isinstance(doc, dict) and set(doc) == {'binary_sha256','package_version',
         'harness_sha256','checks','coverage_harness_sha256','fixture_sha256',
         'fixture_sha256_after','processes','scope'}, 'wrong receipt shape')
    need(doc['binary_sha256'] == sha and doc['coverage_harness_sha256'] == sources
         and set(sources) == {DRIVER,*SUPPORT}
         and doc['harness_sha256'] == {DRIVER.removeprefix('verification/'): sources[DRIVER],
             SUPPORT[0].removeprefix('verification/'): sources[SUPPORT[0]]}, 'foreign binary or source harness')
    need(doc['fixture_sha256'] == FIXTURES and doc['fixture_sha256_after'] == FIXTURES
         and doc['scope'] == SCOPE, 'wrong source fixture or scope')
    checks = doc['checks']
    need(isinstance(checks, dict) and list(checks) == list(CHECKS)
         and all(value is True for value in checks.values()), 'wrong named assertion roster')
    need(isinstance(doc['package_version'],str) and bool(doc['package_version']), 'absent package version')
    return dict(assertions=len(checks), receipt_binary_matches=True, receipt_sources_match=True,
                observation_names=sorted(checks), direct_processes=direct_processes(doc['processes']),
                fixture_sha256=doc['fixture_sha256'], fixture_sha256_after=doc['fixture_sha256_after'],
                package_version=doc['package_version'])


def check_summary(row, expected_version):
    need(row.get('exact_profile_process_roster') is True, 'direct profile roster absent')
    need(row.get('fixture_sha256') == FIXTURES and row.get('fixture_sha256_after') == FIXTURES,
         'source fixture hashes differ')
    need(row.get('package_version') == expected_version, 'package version differs from candidate')
    need(row.get('observation_names') == sorted(CHECKS) and row.get('assertions') == len(CHECKS),
         'named assertion roster differs')
    need(isinstance(row.get('leader_identity'),dict), 'missing exact control owner identity')
    rows = direct_processes(row.get('direct_processes'), row.get('leader_identity'))
    try:
        check_profile_roster(rows, [p['name'] for p in row['profiles']])
    except (ValueError, KeyError, TypeError) as exc:
        raise ValueError('operational cli-entrypoints: invalid exact direct process/profile roster') from exc
