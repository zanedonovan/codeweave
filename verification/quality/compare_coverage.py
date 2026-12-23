"""Measure coverage changes on the same source; account separately for files that changed."""
import argparse
import hashlib
import json
import subprocess
from collections import Counter
from pathlib import Path

METRICS = ('lines', 'branches')

def checked(directory, repo, upstream):
    manifest = json.loads((directory/'manifest.json').read_bytes())
    name = 'coverage-workspace-and-external.json'
    b = (directory/name).read_bytes()
    if hashlib.sha256(b).hexdigest() != manifest['receipts_sha256'][name]:
        raise ValueError('Coverage report does not match the manifest.')
    r = json.loads(b)
    rev = r['commit']
    if manifest['product_commit'] != rev:
        raise ValueError('Coverage subject mismatch.')
    def tree(repository, commit, prefix):
        listing = subprocess.check_output(['git', '-C', repository, 'ls-tree', '-r', '-z', commit, '--', prefix])
        return {p.decode(): fields.split()[2].decode() for entry in listing.split(b'\0') if entry
                for fields, p in [entry.split(b'\t', 1)] if fields.split()[1] == b'blob'}
    hashes = tree(repo, rev, 'crates')
    kernel = tree(upstream, manifest['reference'], 'codegraph-kernel')
    metrics = {}
    groups = {}
    for fname, row in r['per_file'].items():
        parts = Path(fname).parts
        if parts[0] != 'crates' or parts[2] not in ('src', 'build.rs') or fname in r['test_only_modules_under_src']:
            continue
        if fname not in hashes:
            raise ValueError('Source file not tracked by the measured revision.')
        group = 'kernel' if parts[1] == 'kernel' and str(Path('codegraph-kernel', *parts[2:])) in kernel else 'first_party'
        groups[fname] = group
        metrics[fname] = {m: row[m] for m in METRICS}
    for group, totals in [('first_party', r['strict_first_party_without_separate_test_modules']), ('kernel', r['groups']['upstream_derived_kernel'])]:
        if any(sum(row[m][k] for f, row in metrics.items() if groups[f] == group) != totals[m][k]
               for m in METRICS for k in ('hit', 'total')):
            raise ValueError('Partition does not reproduce the original published denominators.')
    return rev, hashes, groups, metrics, r['rustc'], r['llvm'], manifest['reference']

def compare(a, b):
    ra, ha, ga, ma, *ta = a
    rb, hb, gb, mb, *tb = b
    if ta != tb:
        raise ValueError('Compiler, LLVM or reference changed; counts not directly comparable.')
    buckets, changes = {}, []
    for f in sorted(ma.keys() | mb.keys()):
        old, new = ma.get(f), mb.get(f)
        detail = {}
        for m in METRICS:
            av = old[m] if old else {'hit':0,'total':0}
            bv = new[m] if new else {'hit':0,'total':0}
            cls = ('newly_measured' if old is None else 'no_longer_measured' if new is None else
                   'changed_source_or_group' if ha[f] != hb[f] or ga[f] != gb[f] else
                   'changed_instrumentation_count' if av['total'] != bv['total'] else 'identical_source_and_denominator')
            k = (gb.get(f, ga.get(f)), m, cls)
            sums = buckets.setdefault(k, Counter())
            sums.update(files=1, old_hit=av['hit'], old_total=av['total'], new_hit=bv['hit'], new_total=bv['total'])
            if av != bv or cls != 'identical_source_and_denominator':
                detail[m] = {'basis':cls,'old':av if old else None,'new':bv if new else None}
        if detail:
            changes.append({'path':f, 'previous_blob':ha.get(f), 'current_blob':hb.get(f), 'metrics':detail})
    return {'previous':ra, 'current':rb, 'scope':'First-party and upstream-derived kernel reported separately. Identical source/denominator is per Git blob and metric, not proof the same individual branches executed. Newly measured does not imply newly written. No files are removed from the original reports.', 'counts':[{'group':g,'metric':m,'basis':c,**v} for (g,m,c),v in sorted(buckets.items())], 'changed_counts_or_basis':changes}

if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    for n in ('previous','current','repo','upstream','output'):p.add_argument(n,type=Path)
    a=p.parse_args()
    result=compare(checked(a.previous,a.repo,a.upstream),checked(a.current,a.repo,a.upstream))
    a.output.write_text(json.dumps(result,indent=2)+'\n')
