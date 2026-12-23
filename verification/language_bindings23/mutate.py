#!/usr/bin/env python3
"""Small, compiled mutations of the exact source path and UTF-16 projection code."""
import argparse,hashlib,json,subprocess,tempfile
from pathlib import Path
H=Path(__file__).resolve().parent
def sha(data):return hashlib.sha256(data.encode()).hexdigest()
def run():
    prod=(H.parents[1]/'crates/indexer/src/language_dependencies.rs').read_text()
    path=prod[prod.index('fn ident('):prod.index('fn file(')]
    spans=prod[prod.index('struct Spans('):prod.index('    fn pos(')]+'}\n'
    checks="""#[test] fn root_bounded_operands() {
        assert_eq!(local("pkg/sub/file","../base"),Some("pkg/base".into()));
        assert_eq!(local("pkg/sub/file","../../../base"),None);
        assert_eq!(local("pkg/sub/file","x//y"),None);
    }
    #[test] fn raw_byte_offsets_to_utf16() {
        let s="ä🧭\\r\\n三X"; let p=Spans::new(s);
        for (byte, _) in s.char_indices().chain(std::iter::once((s.len(),' '))) {
            assert_eq!(byte-p.excess(byte),s[..byte].encode_utf16().count());
        }
    }"""
    defects=[('ignore-root-escape','parts.pop()?;\n            }','parts.pop();\n            }'),('normalize-empty-segments','"" => return None,','"" => {},'),('count-supplementary-as-one','c.len_utf8() - c.len_utf16()','c.len_utf8() - 1')]
    with tempfile.TemporaryDirectory() as w:
        w=Path(w)
        def trial(s):
            src=w/'test.rs';src.write_text(s)
            subprocess.run(['rustc','--edition=2021','--test',src,'-o',w/'test'],check=True,capture_output=True,timeout=30)
            return subprocess.run([w/'test'],text=True,capture_output=True,timeout=10)
        unit=path+spans+checks;base=trial(unit);assert base.returncode==0 and '2 passed;' in base.stdout
        rows=[]
        for name,old,new in defects:
            assert unit.count(old)==1,old
            r=trial(unit.replace(old,new));fail=[s.split()[1] for s in r.stdout.splitlines() if s.startswith('test ') and s.endswith(' ... FAILED')]
            assert r.returncode==101 and fail,(name,r)
            rows.append(dict(name=name,status='killed',failing=fail))
    return dict(tool=subprocess.check_output(['rustc','--version'],text=True).strip(),source_sha256=sha(prod),operand_section_sha256=sha(path),offset_section_sha256=sha(spans),script_sha256=sha(Path(__file__).read_text()),driver_sha256=sha(checks),baseline_checks=2,scope='isolated unchanged source path and coordinate primitives; not a workspace mutation score',mutants=rows)
if __name__=='__main__':
    a=argparse.ArgumentParser();a.add_argument('out',type=Path);a.parse_args().out.write_text(json.dumps(run(),indent=2)+'\n')
