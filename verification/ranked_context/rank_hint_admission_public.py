"""Additional real CLI/SDK controls for bounded manifest admission."""
import argparse
import json
import os
import pathlib
from rank_hint_public import fixture, run, explore, state, sha


def main(candidate, old, out):
    out.mkdir()
    log = out / 'stderr.log'
    env = os.environ.copy()
    old_env = {**env, 'LLVM_PROFILE_FILE': '/dev/null'}
    rows = []
    for case in ('symlink', 'hardlink', 'oversize'):
        folder = out / case
        folder.mkdir()
        root = folder / 'fixture'
        fixture(root)
        target = root / 'go.mod'
        valid = target.read_bytes()
        target.unlink()
        if case == 'oversize':
            target.write_bytes(valid + b' ' * 65537)
        else:
            outside = folder / 'outside.mod'
            outside.write_bytes(valid)
            if case == 'symlink':
                target.symlink_to(outside)
            else:
                os.link(outside, target)
        db = folder / 'graph.sqlite'
        run(candidate, db, 'admission', env, log, 'index', root)
        result, keys = explore(candidate, root, db, 'admission', env, log)
        hint = state(db, 'admission')
        assert hint == (result['revision'], None, 'superbizagentweb'), (case, hint)
        assert keys[0][1] == 'SuperBizAgentFrontend/SuperBizAgentWidget.ts', (case, keys)
        rows.append({'case': case, 'go_abstained': True, 'npm_retained': True, 'order': keys})
    root = out / 'all-hints-fixture'
    fixture(root)
    old_db = out / 'all-hints-old.sqlite'
    new_db = out / 'all-hints-new.sqlite'
    run(old, old_db, 'allhints', old_env, log, 'index', root)
    run(candidate, new_db, 'allhints', env, log, 'index', root)
    _, old_keys = explore(old, root, old_db, 'allhints', old_env, log, 'SuperBizAgent superbizagentweb')
    _, new_keys = explore(candidate, root, new_db, 'allhints', env, log, 'SuperBizAgent superbizagentweb')
    assert old_keys == new_keys, (old_keys, new_keys)
    rows.append({'case': 'all_hint_words', 'unchanged': True, 'order': new_keys})
    (out / 'receipt.json').write_text(json.dumps({'candidate_cli_sha256': sha(candidate), 'old_cli_sha256': sha(old), 'rows': rows}, indent=2) + '\n')
    print('rank-hints admission checks', len(rows))


if __name__ == '__main__':
    p = argparse.ArgumentParser()
    p.add_argument('binary', type=pathlib.Path)
    p.add_argument('old', type=pathlib.Path)
    p.add_argument('out', type=pathlib.Path)
    a = p.parse_args()
    main(a.binary.resolve(), a.old.resolve(), a.out.resolve())
