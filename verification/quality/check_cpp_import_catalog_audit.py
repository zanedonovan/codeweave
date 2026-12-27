"""Offline lexical controls for the finite C/C++ fixture projection."""
import argparse
import hashlib
import json
import subprocess
from pathlib import Path
import import_catalog_profiles as S

HERE=Path(__file__).resolve().parent
PIN='0be8aa41994daa80a3f2262bed4c6ff12dc4494b'


def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('upstream',type=Path)
    parser.add_argument('node',type=Path)
    args=parser.parse_args()
    up=args.upstream.resolve(strict=True)
    raw=(up/'__tests__/resolution.test.ts').read_bytes()
    assert subprocess.check_output(['git','-C',up,'rev-parse','HEAD'],text=True).strip()==PIN
    assert hashlib.sha256(raw).hexdigest()==S.SOURCE
    assert raw==subprocess.check_output(['git','-C',up,'show',PIN+':__tests__/resolution.test.ts'])
    source=raw.decode()
    def invoke(text,lines=S.CPP_LINES):
        return subprocess.run([args.node.resolve(strict=True),HERE/'cpp_import_catalog_audit.cjs',up],
            input=json.dumps({'file':'resolution.test.ts','source':text,'lines':lines}).encode(),
            capture_output=True,timeout=30)
    good=invoke(source)
    if good.returncode:raise ValueError(good.stderr.decode())
    rows=json.loads(good.stdout)['rows']
    assert [r['line'] for r in rows]==S.CPP_LINES
    assert rows[0]['context']['roster']==['utils.h','main.c']
    assert rows[0]['context']['affirmative']==['utils.h']
    assert rows[4]['context']['spelling']=='myclass'
    assert rows[5]['context']['affirmative']==[]
    anchor=source.index("describe('C/C++ Import Resolution'")
    def change(a,b):return source[:anchor]+source[anchor:].replace(a,b,1)
    faults=[
        ('unbounded predicate',change("fileExists: (p) => p === 'utils.h'","fileExists: () => true"),'unproved fileExists authority'),
        ('mismatched predicate',change("fileExists: (p) => p === 'utils.h'","fileExists: (p) => p === 'other.h'"),'predicate and inventory disagree'),
        ('extra roster',change("['utils.h', 'main.c']","['utils.h', 'other.h']"),'predicate and inventory disagree'),
        ('changed include dirs',change("getCppIncludeDirs: () => ['include']","getCppIncludeDirs: () => ['../include']"),'unproved literal C/C++ catalog'),
        ('foreign API',change('const result = resolveImportPath(','const result = matchReference('),'unproved literal C/C++ search'),
        ('altered assertion',change("expect(result).toBe('utils.h')","expect(result).toBe('other.h')"),'changed original C/C++ body closure'),
        ('changed hook',change('clearCppIncludeDirCache();','loadCppIncludeDirs();'),'changed original C/C++ hook'),
    ]
    for name,bad,marker in faults:
        assert bad!=source,name
        cp=invoke(bad)
        assert cp.returncode and marker in cp.stderr.decode(),(name,cp.stderr.decode())
    cp=invoke(source,sorted(S.CPP_LINES+[2985]))
    assert cp.returncode and 'wrong C/C++ include catalog selection' in cp.stderr.decode()
    print(json.dumps({'pinned_declarations':len(rows),'native_api_sites':8,'adversarial_rejections':len(faults)+1,'original_executions':0},sort_keys=True))


if __name__=='__main__':main()
