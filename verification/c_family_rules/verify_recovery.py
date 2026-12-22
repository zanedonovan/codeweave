#!/usr/bin/env python3
"""Compare all 260 frozen raw source observations; never evaluate analyzed code."""

import argparse
from collections import Counter
import hashlib
import json
import os
from pathlib import Path
import subprocess

ROOT = Path(__file__).resolve().parents[2]
TESTS = ROOT / 'crates/extract/tests'
FIXTURE = 'extraction.test.ts:4145'
FIELDS = {
    'nodes': ('nodes', 'id kind name qualifiedName filePath language startLine endLine startColumn endColumn signature docstring metadata'),
    'edges': ('edges', 'source target kind line column provenance metadata'),
    'refs': ('references', 'fromNodeId referenceName referenceKind line column candidates'),
}


def canonical(value):
    return json.dumps(value, sort_keys=True, ensure_ascii=False, separators=(',', ':'))


def digest(b):
    return hashlib.sha256(b).hexdigest()


def measure(cases, binary):
    result, recovered = {}, {}
    for case in cases:
        req = dict(op='extract', path=case['path'], source=case['source'], language=case['lang'])
        output = subprocess.check_output(
            [binary], input=canonical(req).encode(), timeout=20,
            env={**os.environ, 'LLVM_PROFILE_FILE': os.devnull},
        )
        observed = json.loads(output)
        if 'nativeExtractionError' in observed:
            result[case['id']] = {'parse_error': observed['nativeExtractionError']}
            continue
        failures = {}
        for label, (property_name, fields) in FIELDS.items():
            raw = [[row.get(key) for key in fields.split()] for row in observed['facts'][property_name]]
            difference = Counter(map(canonical, raw))
            difference.subtract(map(canonical, case[label]))
            delta = [[n, json.loads(row)] for row, n in sorted(difference.items()) if n]
            if delta:
                failures[label] = delta
            if case['id'] == FIXTURE:
                recovered[label] = {
                    'count': len(raw),
                    'sorted_multiset_sha256': digest(canonical(sorted(map(canonical, raw))).encode()),
                }
        if failures:
            result[case['id']] = failures
    return dict(binary_sha256=digest(binary.read_bytes()), exact=len(cases)-len(result),
                signed_delta_sha256=digest(canonical(result).encode()), recovered_fixture=recovered), result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('fresh_corpus', type=Path, help='independently regenerated pinned WASM golden directory')
    for argument in ('previous', 'before_unicode_fix', 'corrected', 'output'):
        parser.add_argument(argument, type=Path)
    args = parser.parse_args()
    pinned = TESTS / 'vitest-corpus'
    shards = sorted(pinned.iterdir())
    assert len(shards) == 7 and {p.name for p in shards} == {p.name for p in args.fresh_corpus.iterdir()}
    assert all(f.read_bytes() == (args.fresh_corpus / f.name).read_bytes() for f in shards)
    cases = [json.loads(line) for f in shards if f.suffix == '.jsonl' for line in f.read_text().splitlines()]
    assert len({c['id'] for c in cases}) == len(cases) == 260 and len({c['lang'] for c in cases}) == 19
    assert all(c['errors'] == [] and digest(c['source'].encode()) == c['sha256'] for c in cases)
    case, = (c for c in cases if c['id'] == FIXTURE)
    historical_ledger = Path(__file__).with_name('phase14-corrected-differences.json').read_bytes()
    assert digest(historical_ledger) == '6b29aeec775f3187df59eb53f6431f5819853fce52b0ff679805d7afffdee3d4'
    known = json.loads(historical_ledger)
    original = {**known, FIXTURE: {'parse_error': 'cannot extract file: parse tree contains syntax errors; no graph produced'}}
    assert len(known) == 15 and len(original) == 16
    results = {}
    for role, expected in [('previous', original), ('before_unicode_fix', known), ('corrected', known)]:
        row, actual = measure(cases, getattr(args, role).resolve())
        assert actual == expected, f'{role}: unexpected full signed discrepancy ledger'
        results[role] = row
    report = dict(reference=json.loads((pinned/'manifest.json').read_bytes())['revision'],
                  faceted_scope='All canonical raw graph record fields including multiplicities. Not C compiler or whole-project parity.',
                  script_sha256=digest(Path(__file__).read_bytes()), corpus_sha256={f.name:digest(f.read_bytes()) for f in shards},
                  cases=len(cases), previous_subject='582ad98', pre_correction_subject='107b9ad',
                  recovered={k:case[k] for k in ('id', 'test', 'path', 'lang', 'sha256')}, probes=results)
    args.output.write_text(json.dumps(report, ensure_ascii=False, indent=2)+'\n')


if __name__ == '__main__':
    main()
