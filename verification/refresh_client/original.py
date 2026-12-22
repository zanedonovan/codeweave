"""Exact pinned TOML serialization bodies plus separately labeled reference-only global workflows."""
import argparse,hashlib,importlib.util,json,os,re,tempfile
from pathlib import Path
HERE=Path(__file__).resolve().parent
def h(f):return hashlib.sha256(Path(f).read_bytes()).hexdigest()
ss=importlib.util.spec_from_file_location('lane',HERE.parent/'portable_bodies/run.py')
lib=importlib.util.module_from_spec(ss);ss.loader.exec_module(lib)
GROUP='Installer targets — TOML serializer (Codex backbone) '
def inventory(src):
    lines=src.decode().splitlines();rows={}
    def add(line,s):assert s not in rows;rows[s]=line
    for line in (1295,1305,1312,1320,1347,1363,1370,1385,1414):
        m=re.fullmatch(r"\s*it\('([^']*)',.*",lines[line-1]);assert m;add(line,GROUP+m[1])
    for n,labels in [(1439,['table','array-of-tables']),(1463,['basic','literal'])]:
        assert lines[n-1].strip()=='it.each(['
        values=[re.match(r"\s*\['([^']+)',",l)[1] for l in lines[n:n+2]]
        m=re.match(r"\s*\]\)\('([^']*)',",lines[n+2]);assert m and values==labels and m[1].count('%s')==1
        for label in labels:add(n,GROUP+m[1].replace('%s',label))
    extra={}
    for n in (1581,1634,1644,1660):
        m=re.match(r"\s*it\('((?:\\'|[^'])*)',",lines[n-1]);assert m
        title=m[1].replace("\\'","'")
        name='uninstallTargets sweep (spannercg uninstall)' if n==1581 else 'refreshTargets sweep (spannercg install --refresh)'
        extra['Installer — '+name+' '+title]=n
    return rows,extra
def run(up,cli,probe):
    files=lib.pinned_tests(up,lib.PIN,['installer-targets']);src=files['installer-targets'];
    if hashlib.sha256(src).hexdigest()!='5da01499c2492db3322cd15f9e39899c31e86953eaa41f9fed27bf41208e6abe':raise ValueError('unexpected pinned source')
    begin=(h(cli),h(probe));rows,extra=inventory(src)
    pattern=lambda d:'^(?:'+'|'.join(map(re.escape,d))+')$'
    with tempfile.TemporaryDirectory() as w:
      allrows=rows|extra
      old=lib.lane(Path(w),up,cli,False,files,pattern=pattern(allrows),expected_count=len(allrows),require_assertions=True)
      os.environ['CODEWEAVE_TOML_PROBE']=str(probe)
      try:native=lib.lane(Path(w),up,cli,True,files,pattern=pattern(rows),expected_count=len(rows),require_assertions=True,alias_names=('../src/installer/targets/toml',),adapter_path=HERE/'adapter.mjs')
      finally:del os.environ['CODEWEAVE_TOML_PROBE']
    if (h(cli),h(probe))!=begin:raise ValueError('binary changed')
    if set(x[1] for x in old)!=set(allrows) or set(x[1] for x in native)!=set(rows):raise ValueError('unbound declaration')
    return dict(upstream=lib.PIN,source_sha256=hashlib.sha256(src).hexdigest(),cli_sha256=begin[0],helper_sha256=begin[1],production_editor_sha256=h(HERE.parents[1]/'crates/cli/src/lifecycle/config/managed_toml.rs'),helper_source_sha256=h(HERE.parents[1]/'crates/cli/examples/managed_toml_probe.rs'),harness_sha256={str(x.relative_to(HERE.parent)):h(x) for x in (Path(__file__).resolve(),HERE/'adapter.mjs',HERE.parent/'portable_bodies/run.py')},
        cases=[dict(line=line,title=t,reference=old['installer-targets.test.ts',t],native=native.get(('installer-targets.test.ts',t)),scope='pure production buffer API' if t in rows else 'global original workflow only; no native all-target sweep') for t,line in allrows.items()])
if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('upstream',type=Path);p.add_argument('cli',type=Path);p.add_argument('probe',type=Path);p.add_argument('out',type=Path)
    a=p.parse_args();d=run(a.upstream.resolve(),a.cli.resolve(),a.probe.resolve());a.out.write_text(json.dumps(d,indent=2)+'\n')
    print(sum(r['reference']['status']=='passed' for r in d['cases']),'of 17 original;',sum(r['native'] and r['native']['status']=='passed' or 0 for r in d['cases']),'of 13 native shared editor')
