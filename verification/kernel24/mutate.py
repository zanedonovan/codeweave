#!/usr/bin/env python3
"""Exercise two temporary faults in the actual member operator certificate with its locked native C++ grammar."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import tempfile
import tomllib

ROOT = Path(__file__).resolve().parents[2]
KERNEL = ROOT / 'crates/kernel/src'
SOURCE = KERNEL / 'ccpp/member_operator.rs'
TEST = """
mod member_operator;
mod limits;
mod textutil;
fn grammar_for(lang: &str) -> Option<tree_sitter::Language> {
    (lang == "cpp").then(|| tree_sitter_cpp::LANGUAGE.into())
}
const SRC: &str = "struct It { int operator*() const { return 1; } };\nint read_it(const It &it){ return it.operator *(); }";
#[test] fn accept_niladic() {
    assert!(member_operator::certified_cpp_member_tree(SRC).is_some());
}
#[test] fn reject_other_arity() {
    assert!(member_operator::certified_cpp_member_tree(&SRC.replace("operator *()", "operator *(other)")).is_none());
}
#[test] fn independent_syntax_error() {
    assert!(member_operator::certified_cpp_member_tree(&(SRC.to_owned()+"\nint bad = (;")).is_none());
}
"""
ANCHOR = '(op.kind() == "*" && args.child_count() == 2)'
FAULTS = [('deny-niladic-dereference', 'false', 'accept_niladic'),
          ('accept-arguments-for-dereference', '(op.kind() == "*")', 'reject_other_arity')]


def digest(raw):
    return hashlib.sha256(raw).hexdigest()


def run(output):
    with tempfile.TemporaryDirectory() as work:
        at = Path(work)
        src = at / 'src'
        src.mkdir()
        (at / 'Cargo.toml').write_text('[package]\nname="kernel24-guard"\nversion="0.0.0"\nedition="2021"\n[workspace]\n[dependencies]\ntree-sitter="=0.25.10"\ntree-sitter-cpp="=0.23.4"\n')
        shutil.copyfile(ROOT / 'Cargo.lock', at / 'Cargo.lock')
        # Reuse the production bounds / line index, not a surrogate parse or a
        # claimed operator parser in Python. Never share mutated target artifacts.
        shutil.copyfile(KERNEL / 'limits.rs', src / 'limits.rs')
        line_fn = re.search(r'^pub fn line_starts\(src: &str\).*?^\}$',
                            (KERNEL / 'textutil.rs').read_text(), re.M | re.S)
        assert line_fn
        (src / 'textutil.rs').write_text(line_fn[0])
        (src / 'lib.rs').write_text(TEST)
        subject = SOURCE.read_text()
        assert subject.count(ANCHOR) == 1
        path = src / 'member_operator.rs'
        path.write_text(subject)
        env = dict(os.environ, CARGO_TARGET_DIR=str(at/'target'), CARGO_BUILD_JOBS='2',
                   CARGO_INCREMENTAL='0', CARGO_PROFILE_TEST_DEBUG='0', CARGO_PROFILE_DEV_DEBUG='0')
        def cargo(*args):
            return subprocess.run(['cargo', *args], cwd=at, env=env, text=True,
                                  stdout=subprocess.PIPE, stderr=subprocess.STDOUT, timeout=300)
        locked = cargo('metadata', '--offline', '--format-version', '1')
        assert locked.returncode == 0, locked.stdout[-900:]
        def dep_set(p):
            return {(d['name'], d['version'], d['source'], d['checksum']) for d in tomllib.loads(p.read_text())['package'] if 'source' in d}
        assert dep_set(at/'Cargo.lock') <= dep_set(ROOT/'Cargo.lock')
        base = cargo('test', '--offline', '--locked', '--lib')
        assert base.returncode == 0 and 'test result: ok. 3 passed;' in base.stdout, base.stdout[-1000:]
        faults = []
        for name, substitute, witness in FAULTS:
            path.write_text(subject.replace(ANCHOR, substitute))
            trial = cargo('test', '--offline', '--locked', '--lib')
            failed = re.findall(r'^test (\S+) \.\.\. FAILED$', trial.stdout, re.M)
            assert trial.returncode != 0 and failed == [witness], (name, trial.stdout[-1200:])
            faults.append({'fault': name, 'failed_only': failed})
    output.write_text(json.dumps({'source_sha256': digest(SOURCE.read_bytes()),
                      'harness_sha256': digest(Path(__file__).read_bytes()), 'control_cases': 3,
                      'actual_selected_mutants': faults}, indent=2)+'\n')

if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('output', type=Path)
    run(p.parse_args().output)
