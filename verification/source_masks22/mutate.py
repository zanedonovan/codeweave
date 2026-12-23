#!/usr/bin/env python3
"""Isolated faults in two exact dependency-free production sections, not a workspace mutation score."""
import argparse,hashlib,json,subprocess,tempfile
from pathlib import Path
H=Path(__file__).resolve().parent
R=H.parents[1]
def sha(s): return hashlib.sha256(s.encode()).hexdigest()
def section(src,a,b):
    assert src.count(a)==1 and src.count(b)==1
    return src[src.index(a):src.index(b)]
def run(out):
    mask=(R/'crates/kernel/src/source_mask.rs').read_text()
    theme=(R/'crates/extract/src/templates/theme_sections.rs').read_text()
    proj=section(mask,'struct Projection','fn document_string')
    enum=section(mask,'#[derive(Clone, Copy','const LIMIT:')
    layout=section(theme,'fn relative(','pub(super) fn write(')
    tests='#[cfg(test)] mod tests { use super::target; #[test] fn exact_theme_scope'+theme.split('    #[test]\n    fn exact_theme_scope',1)[1]
    driver='''use std::{borrow::Cow,ops::Range};
#[test] fn scalar_widths_and_newline(){
    for (mode,want) in [(Coordinates::Bytes,"a     \\n   z"),(Coordinates::Utf16,"a   \\n z")]{
        let src="a🧭\\r\\n中z";let mut m=Projection::new(src,mode);
        m.hide(1..src.len()-1).unwrap();assert_eq!(m.finish(),want);
    }
}
'''
    unit=enum+proj+driver+'mod scope{'+layout+tests+'}'
    faults=[
        ('use-utf8-when-utf16-requested','Coordinates::Utf16 => c.len_utf16(),','Coordinates::Utf16 => c.len_utf8(),'),
        ('mask-line-feed',"if c == '\\n' {","if false {"),
        ('allow-ambiguous-theme-anchor','if matches.next().is_some() {','if false {'),
    ]
    with tempfile.TemporaryDirectory() as w:
        w=Path(w)
        def trial(s):
            (w/'lib.rs').write_text(s)
            subprocess.run(['rustc','--edition=2021','--test',w/'lib.rs','-o',w/'trial'],check=True,capture_output=True)
            return subprocess.run([w/'trial'],text=True,capture_output=True,timeout=10)
        base=trial(unit);assert base.returncode==0 and '2 passed;' in base.stdout,base.stdout
        rows=[]
        for name,old,new in faults:
            assert unit.count(old)==1
            r=trial(unit.replace(old,new));fail=[s.split()[1] for s in r.stdout.splitlines() if s.startswith('test ') and s.endswith(' ... FAILED')]
            assert r.returncode!=0 and fail, r.stdout
            rows.append(dict(name=name,status='killed',failing=fail))
    out.write_text(json.dumps(dict(tool=subprocess.check_output(['rustc','--version'],text=True).strip(),
      source_sha256={'source_mask.rs':sha(mask),'theme_sections.rs':sha(theme)},section_sha256={'projection':sha(proj),'theme_scope':sha(layout)},driver_sha256=sha(driver),script_sha256=sha(Path(__file__).read_text()),baseline=2,scope='isolated unchanged production coordinate projection and theme qualification',mutations=rows),indent=2)+'\n')
if __name__=='__main__':
    a=argparse.ArgumentParser();a.add_argument('out',type=Path);run(a.parse_args().out)
