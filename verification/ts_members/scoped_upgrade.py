"""Reproduce the phase-14 scoped regression on frozen phase-14 and repaired CLIs.
A real local SQLite archive is carried across the two binaries; no source is executed."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess
import tempfile


def sha(path):
    with path.open('rb') as f:
        return hashlib.file_digest(f, 'sha256').hexdigest()


def run(before, after):
    evidence = []
    with tempfile.TemporaryDirectory() as td:
        temp = Path(td)
        root = temp / "project"
        root.mkdir()
        provider = root / "provider.ts"
        provider.write_text("export class Helper { other(){return 4;} }")
        (root / "use.ts").write_text("import {Helper as H} from './provider'; export function use(){const h = new H(); return h.greet();}")
        ordinary = provider.read_text()
        static = "export class Helper { static greet(){return 3;} }"

        def cli(exe, *args, fail=None):
            p = subprocess.run([exe, '--db', temp / 'graph.sqlite', '--repo','r','--json', *args],
                               env={**os.environ, "LLVM_PROFILE_FILE":str(temp/'profile-%p.profraw')},
                               capture_output=True, text=True, cwd=temp)
            if fail:
                assert p.returncode and fail in p.stderr, (p.returncode, p.stdout, p.stderr)
                return
            assert p.returncode == 0, (p.returncode, p.stdout, p.stderr)
            return json.loads(p.stdout)

        def revision(exe):
            return cli(exe,'status')['revision']

        def incoming():
            graph = cli(after, 'callers', 'greet', '--file', 'provider.ts')
            ids = {e['from']['id'] for e in graph['edges'] if e['kind']=='calls'}
            return sorted(n['name'] for n in graph['nodes'] if n['id'] in ids)

        old = cli(before,'index',root)['revision']
        provider.write_text(static)
        cli(before,'sync',root,'--path','provider.ts',fail='outside the ordinary-module proof')
        assert revision(before) == old
        evidence.append('phase14 rejects inert static declaration; archive unchanged')
        cli(after,'sync',root,'--path','provider.ts',fail='stale proof version')
        assert revision(after)==old
        evidence.append('new binary refuses stale proof; archive unchanged')
        provider.write_text(ordinary)
        full = cli(after,'sync',root)
        assert full['published'] and full['revision']!=old and full['sourceChanges']['modified']==[]
        evidence.append('explicit full reconciliation upgrades unchanged source')
        provider.write_text(static)
        assert cli(after,'sync',root,'--path','provider.ts')['published'] and incoming()==[]
        evidence.append('scoped inert static declaration admitted; instance call absent')
        provider.write_text("export class Helper { greet(){return 2;} }")
        assert cli(after,'sync',root,'--path','provider.ts')['published'] and incoming()==['use']
        evidence.append('instance method restored, publicly navigable')
        (root/'f.ts').write_text("import {Helper as H} from './provider'; export function staticUse(){return H.greet();}")
        assert cli(after,'sync',root,'--path','f.ts')['published']
        current = revision(after)
        provider.write_text(static)
        cli(after,'sync',root,'--path','provider.ts',fail='binds an imported static')
        assert revision(after)==current and incoming()==['use']
        evidence.append('actual saved niladic static caller blocks selective update; graph and revision unchanged')
        cli(after,'sync',root)
        assert incoming()==['staticUse']
        evidence.append('explicit full sync publishes only correctly bound static call')
        return dict(subjects={'before_sha256':sha(before),'after_sha256':sha(after)}, checks=evidence)


if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__)
    for v in ('before','after','output'):
        p.add_argument(v,type=Path)
    opt=p.parse_args()
    report=run(opt.before.resolve(),opt.after.resolve())
    opt.output.write_text(json.dumps(report,indent=2)+'\n')
    print(f"{len(report['checks'])} archive and CLI controls passed")
