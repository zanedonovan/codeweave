"""One current Linux reference-QA archive; never a release checksum set."""
import argparse
from contextlib import contextmanager
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import stat
import tempfile

from release import ROOT, MAX_COMPRESSED_BYTES, archive_stat, name, unpack

SCOPE = 'linux-reference-qa-only'
TARGET = 'x86_64-unknown-linux-gnu'
REPO = 'zanedonovan/codeweave'
STAMP = 'linux-qa-producer.json'
MANIFEST = 'linux-qa.SHA256SUMS'
IDENTITY_KEYS = {'scope', 'repository', 'commit', 'tree', 'run_id', 'run_attempt', 'target'}


def need(ok, message):
    if not ok:
        raise ValueError(message)


def regular(path):
    observed = path.lstat()
    need(path.absolute() == path.resolve(strict=True) and stat.S_ISREG(observed.st_mode)
         and observed.st_nlink == 1, 'expected canonical single-link regular QA artifact: ' + path.name)
    return observed


@contextmanager
def held_regular(path, limit=MAX_COMPRESSED_BYTES, *, allow_empty=False):
    before = regular(path)
    need((0 if allow_empty else 1) <= before.st_size <= limit, 'QA artifact exceeds byte bound: ' + path.name)
    flags = os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK
    with os.fdopen(os.open(path, flags), 'rb') as stream:
        identity = archive_stat(os.fstat(stream.fileno()))
        need(identity == archive_stat(before), 'QA artifact changed before open')
        yield stream
        need(identity == archive_stat(os.fstat(stream.fileno())) == archive_stat(regular(path)),
             'QA artifact changed while reading')


def chunks(stream):
    remaining = os.fstat(stream.fileno()).st_size
    while remaining:
        part = stream.read(min(remaining, 1024*1024))
        need(bool(part), 'QA artifact truncated during reading')
        remaining -= len(part)
        yield part
    need(stream.read(1) == b'', 'QA artifact grew during reading')


def digest(path):
    with held_regular(path) as stream:
        h = hashlib.sha256()
        for part in chunks(stream):
            h.update(part)
        return h.hexdigest()


def identity(commit, tree, run, attempt, repository=REPO):
    need(repository == REPO and all(re.fullmatch(r'[0-9a-f]{40}', s) for s in (commit, tree))
         and all(re.fullmatch(r'[1-9][0-9]*', s) for s in (run, attempt)), 'invalid Linux QA identity')
    return dict(scope=SCOPE, repository=repository, commit=commit, tree=tree,
                run_id=run, run_attempt=attempt, target=TARGET)


def context(root=ROOT):
    need(os.environ.get('GITHUB_EVENT_NAME') == 'push' and
         re.fullmatch(r'refs/heads/qa/reference-linux-[A-Za-z0-9._-]+', os.environ.get('GITHUB_REF', '')),
         'Linux archive QA requires the explicit push route')
    def git(*args):
        return subprocess.check_output(['git', '-C', root, *args], text=True).strip()
    commit = os.environ.get('GITHUB_SHA', '')
    need(git('rev-parse', 'HEAD') == commit, 'candidate checkout mismatch')
    subprocess.run(['git', '-C', root, 'diff', '--quiet', 'HEAD', '--'], check=True)
    return identity(commit, git('rev-parse', 'HEAD^{tree}'), os.environ.get('GITHUB_RUN_ID', ''),
                    os.environ.get('GITHUB_RUN_ATTEMPT', ''), os.environ.get('GITHUB_REPOSITORY', ''))


def validate_identity(expected):
    need(set(expected) == IDENTITY_KEYS and expected == identity(expected['commit'], expected['tree'],
         expected['run_id'], expected['run_attempt'], expected['repository']), 'wrong QA identity')


def exact_files(directory, names):
    need(directory.is_dir() and directory.absolute() == directory.resolve(strict=True) and
         {p.name for p in directory.iterdir()} == set(names), 'unexpected Linux QA artifact inventory')
    for key in names:
        regular(directory / key)


def small_bytes(path, limit=16384):
    with held_regular(path,limit) as stream:
        result = stream.read(limit+1)
        need(len(result) <= limit, 'oversized Linux QA metadata')
        return result


def read_stamp(path):
    def unique(pairs):
        out = {}
        for k, v in pairs:
            need(k not in out, 'duplicate Linux QA producer field')
            out[k] = v
        return out
    return json.loads(small_bytes(path), object_pairs_hook=unique)


def manifest_row(asset):
    return (digest(asset) + '  ' + asset.name + '\n').encode('ascii')


def observed(tag, directory, staged, expected, root):
    """Strictly verify one producer sidecar and every vetted archive member."""
    validate_identity(expected)
    asset = directory / name(tag, TARGET)
    sidecar = asset.with_name(asset.name + '.sha256')
    row = manifest_row(asset)
    side_bytes = small_bytes(sidecar)
    need(side_bytes == row, 'Linux QA producer sidecar mismatch')
    side = hashlib.sha256(side_bytes).hexdigest()
    unpack(tag, TARGET, directory, staged, root)
    need(manifest_row(asset) == row and small_bytes(sidecar) == side_bytes,
         'Linux QA archive or producer sidecar changed')
    return dict(expected, archive=asset.name, archive_sha256=row[:64].decode('ascii'),
                sidecar_sha256=side, member_sha256=digest(staged / 'codeweave'))


def produce(tag, directory, binary, expected, root=ROOT):
    archive = name(tag, TARGET)
    exact_files(directory, {archive, archive + '.sha256'})
    with tempfile.TemporaryDirectory(dir=directory.parent) as tmp:
        stamp = observed(tag, directory, Path(tmp) / 'unpacked', expected, root)
        need(stamp['member_sha256'] == digest(binary), 'archive member differs from native producer executable')
    with (directory / STAMP).open('x') as out:
        json.dump(stamp, out, sort_keys=True)
        out.write('\n')


def check_stamp(tag, directory, staged, expected, root, verified=False):
    archive = name(tag, TARGET)
    keys = {archive, archive + '.sha256', STAMP}
    if verified:
        keys.add(MANIFEST)
    exact_files(directory, keys)
    original_stamp = small_bytes(directory / STAMP)
    stamp = read_stamp(directory / STAMP)
    need(stamp == observed(tag, directory, staged, expected, root), 'wrong Linux QA producer identity or member')
    need(small_bytes(directory / STAMP) == original_stamp, 'Linux QA producer stamp changed')
    row = (stamp['archive_sha256'] + '  ' + stamp['archive'] + '\n').encode('ascii')
    need(manifest_row(directory / archive) == row and small_bytes(directory / (archive + '.sha256')) == row,
         'archive changed after verification')
    if verified:
        need(small_bytes(directory / MANIFEST) == row, 'wrong one-target QA checksum manifest')
    return row


def collect(tag, source, destination, expected, root=ROOT):
    validate_identity(expected)
    need(not destination.exists() and not destination.is_symlink() and destination.parent.absolute() == destination.parent.resolve(strict=True), 'destination must be canonical and absent')
    artifact = 'native-linux-qa-' + expected['run_attempt'] + '-' + TARGET
    need(source.is_dir() and source.absolute() == source.resolve(strict=True) and {p.name for p in source.iterdir()} == {artifact},
         'expected one current-attempt Linux QA artifact')
    origin = source / artifact
    archive = name(tag, TARGET)
    keys = {archive, archive + '.sha256', STAMP}
    exact_files(origin, keys)
    with tempfile.TemporaryDirectory(dir=destination.parent) as tmp:
        stage = Path(tmp) / 'qa'
        stage.mkdir()
        for key in keys:
            bound = 16384 if key != archive else MAX_COMPRESSED_BYTES
            with held_regular(origin / key,bound) as inp, (stage / key).open('xb') as out:
                for part in chunks(inp):
                    out.write(part)
        row = check_stamp(tag, stage, Path(tmp) / 'unpacked', expected, root)
        (stage / MANIFEST).write_bytes(row)
        need(not destination.exists() and not destination.is_symlink() and destination.parent.absolute() == destination.parent.resolve(strict=True), 'QA destination changed before promotion')
        stage.rename(destination)


def prepare(tag, directory, destination, expected, root=ROOT):
    need(not destination.exists() and not destination.is_symlink() and destination.parent.absolute() == destination.parent.resolve(strict=True), 'destination must be canonical and absent')
    with tempfile.TemporaryDirectory(dir=destination.parent) as tmp:
        stage = Path(tmp) / 'unpacked'
        check_stamp(tag, directory, stage, expected, root, verified=True)
        need(not destination.exists() and not destination.is_symlink() and destination.parent.absolute() == destination.parent.resolve(strict=True), 'QA destination changed before promotion')
        stage.rename(destination)


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('action', choices=('produce', 'collect', 'prepare'))
    p.add_argument('tag')
    p.add_argument('source', type=Path)
    p.add_argument('destination', type=Path)
    a = p.parse_args()
    {'produce': produce, 'collect': collect, 'prepare': prepare}[a.action](a.tag, a.source, a.destination, context())


if __name__ == '__main__':
    main()
