"""Replay exact audited original declarations on the separate candidate library probe."""
import hashlib,importlib.util,re,tempfile
import library_probe as L
import extraction_shards as S
from pathlib import Path
HERE=Path(__file__).resolve().parent; V=HERE.parent
spec=importlib.util.spec_from_file_location('extract_shard_lane',V/'portable_bodies/run.py')
lane=importlib.util.module_from_spec(spec);spec.loader.exec_module(lane)
def source_key(rows):
    files={r['file'] for r in rows}
    if files=={'extraction.test.ts'}:return 'extraction'
    if files=={S.OBJECT_FILE+'.test.ts'} and sorted(r['line'] for r in rows)==list(S.OBJECT_LINES):return S.OBJECT_FILE
    raise ValueError('unrecognized extraction source/roster')
def run(up,probe,rows):
    file=source_key(rows)
    p=lane.pinned_tests(up,lane.PIN,(file,))
    keys={(r['file'],r['title']) for r in rows}
    if len(keys)!=len(rows): raise ValueError('repeated extraction identity')
    pattern='^(?:'+'|'.join(re.escape(r['title']) for r in rows)+')$'
    with tempfile.TemporaryDirectory() as work:
        base=Path(work);subject=base/'library-probe';L.copy_held(probe,subject,L.PROBE_LIMIT,L.held_digest(probe,L.PROBE_LIMIT));subject.chmod(0o700)
        opts=dict(pattern=pattern,expected_count=len(rows),require_assertions=True,adapter_path=V/'extended_bodies/extract-adapter.mjs',support_modules={'source-core.mjs':V/'extraction_bodies/adapter.mjs'},alias_names=('../src/extraction/languages/c-cpp','../src/extraction/tree-sitter','../src/extraction/grammars','../src/extraction','../src/utils','../src'),deny_source_fallback=True)
        a=lane.lane(base,up,subject,False,p,**opts);b=lane.lane(base,up,subject,True,p,**opts)
        if set(a)!=keys or set(b)!=keys or lane.pinned_tests(up,lane.PIN,(file,))!=p:raise ValueError('changed extraction selection')
        return {'upstream':lane.PIN,'probe_sha256':lane.digest(subject),'source_sha256':hashlib.sha256(p[file]).hexdigest(),'scope':'candidate-library-probe (not packaged CLI)', 'cases':[dict(**r,reference=a[r['file'],r['title']],rust=b[r['file'],r['title']]) for r in rows]}
