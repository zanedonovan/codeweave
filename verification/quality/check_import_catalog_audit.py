"""Offline lexical source control, requires the pinned upstream and Node; never executes originals."""
import argparse,hashlib,json,subprocess
from pathlib import Path
import import_catalog_profiles as S
HERE=Path(__file__).resolve().parent
PIN='0be8aa41994daa80a3f2262bed4c6ff12dc4494b'
def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('upstream',type=Path);parser.add_argument('node',type=Path)
    a=parser.parse_args();up=a.upstream.resolve(strict=True)
    assert subprocess.check_output(['git','-C',up,'rev-parse','HEAD'],text=True).strip()==PIN
    raw=(up/'__tests__/resolution.test.ts').read_bytes()
    assert hashlib.sha256(raw).hexdigest()==S.SOURCE
    assert raw==subprocess.check_output(['git','-C',up,'show',PIN+':__tests__/resolution.test.ts'])
    src=raw.decode()
    def invoke(source):
        return subprocess.run([a.node.resolve(strict=True),HERE/'import_catalog_audit.cjs',up],input=json.dumps({'file':'resolution.test.ts','source':source,'lines':S.LINES}).encode(),capture_output=True,timeout=30)
    good=invoke(src)
    if good.returncode!=0:raise ValueError(good.stderr.decode())
    result=json.loads(good.stdout)
    assert [r['line'] for r in result['rows']]==S.LINES
    assert sum(len(r['calls']) for r in result['rows'])==15
    anchor=src.index('describe(\'Import Resolver\'')
    tests=[
        ("changed hook",src.replace("fs.mkdtempSync(path.join(os.tmpdir(), 'codegraph-resolution-test-'))","fs.mkdirSync(path.join(os.tmpdir(), 'codegraph-resolution-test-'))",1),"changed original import hook"),
        ("changed helper",src[:anchor]+src[anchor:].replace("byQName[q] ?? []","byQName['wrong'] ?? []",1),"unreviewed outer import binding"),
        ("mismatched roster",src[:anchor]+src[anchor:].replace("getAllFiles: () => ['src/components/utils.ts', 'src/components/utils/index.ts']","getAllFiles: () => ['src/components/utils.ts', 'foreign.ts']",1),"context file roster disagreement"),
        ("foreign API",src[:anchor]+src[anchor:].replace("const result = resolveImportPath(","const result = matchReference(",1),"unapproved direct import call"),]
    for name,changed,marker in tests:
        assert changed!=src,name
        cp=invoke(changed)
        assert cp.returncode!=0 and marker in cp.stderr.decode(),(name,cp.stderr.decode())
    print(json.dumps({'pinned_declarations':len(result['rows']),'native_api_sites':15,'adversarial_rejections':len(tests),'original_executions':0},sort_keys=True))
if __name__=='__main__':main()
