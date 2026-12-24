"""Selected production XML parser guard inversions, compiled without Cargo or stand-ins."""
from pathlib import Path
import hashlib
import json
import re
import subprocess
import sys
import tempfile

HERE=Path(__file__).resolve().parent
ROOT=HERE.parents[1]
FILES={name:ROOT/'crates/extract/src/templates'/name for name in ('lex.rs','xml_authority.rs')}
MUTANTS={
    'omit-consumed-gap':(
        'if stack.is_empty() || !gap(&src[end..tag.span.start], stack.len() > 1) {',
        'if stack.is_empty() {',
        'wholly_consumed_mapper_preserves_opaque_and_character_data_only'),
    'allow-closing-attributes':(
        'return (trim(tag.attrs).is_empty() && !tag.empty).then(Vec::new);',
        'return (!tag.empty).then(Vec::new);',
        'wholly_consumed_mapper_preserves_opaque_and_character_data_only'),
    'allow-unknown-text-entity':(
        'ordinary.contains("]]>") || !text_references(ordinary)',
        'ordinary.contains("]]>")',
        'wholly_consumed_mapper_preserves_opaque_and_character_data_only'),
    'accept-arbitrary-doctype':(
        "supported.then_some(tail.trim_start_matches(space).strip_prefix('>')?)",
        "Some(tail.trim_start_matches(space).strip_prefix('>')?)",
        'exact_prolog_and_root_boundaries'),
}
def sha(data):return hashlib.sha256(data).hexdigest()
def measure():
    originals={k:p.read_bytes() for k,p in FILES.items()}
    text=originals['xml_authority.rs'].decode()
    harness=b'#![allow(dead_code)]\nmod lex;\nmod xml_authority;\n'
    results=[]
    for name in ('baseline',*MUTANTS):
        amended=text
        test=None
        if name!='baseline':
            before,after,test=MUTANTS[name]
            assert text.count(before)==1,(name,'selected production guard not unique')
            amended=text.replace(before,after,1)
        with tempfile.TemporaryDirectory() as d:
            root=Path(d);binary=root/'tests';(root/'main.rs').write_bytes(harness)
            (root/'lex.rs').write_bytes(originals['lex.rs']);(root/'xml_authority.rs').write_text(amended)
            compile=subprocess.run(['rustc','--edition=2024','--test','-C','debuginfo=0',root/'main.rs','-o',binary],
                                   capture_output=True,timeout=60)
            assert compile.returncode==0,(name,compile.stderr.decode(errors='replace'))
            run=subprocess.run([binary,'--test-threads=1'],capture_output=True,timeout=30)
            output=run.stdout.decode()
            summary=re.search(r'test result: (ok|FAILED)\. (\d+) passed; (\d+) failed; (\d+) ignored;',output)
            assert summary,(name,output)
            status,passed,failed,ignored=summary.groups()
            assert int(passed)+int(failed)==3 and ignored=='0'
            if name=='baseline':
                assert run.returncode==0 and status=='ok' and passed=='3'
            else:
                assert run.returncode!=0 and status=='FAILED' and int(failed)>0 and f'xml_authority::tests::{test} ... FAILED' in output,(name,output)
            results.append(dict(name=name,compiled=True,source_sha256=sha(amended.encode()),
                compile_log_sha256=sha(compile.stdout+compile.stderr),binary_sha256=sha(binary.read_bytes()),
                exit_code=run.returncode,output_sha256=sha(run.stdout+run.stderr),
                passed=int(passed),failed=int(failed),expected_failed_test=test))
    assert originals=={k:p.read_bytes()for k,p in FILES.items()}
    return dict(driver_sha256=sha(Path(__file__).read_bytes()),production_source_sha256={k:sha(v) for k,v in originals.items()},
        harness_sha256=sha(harness),rustc=subprocess.check_output(['rustc','--version'],text=True).strip(),results=results,
        scope='Actual complete production XML authority and its reused lexer compiled in isolated rustc test crates. Same embedded source tests for baseline and each one-guard fault. No stand-in parser, whole-program mutation percentage or graph-publication credit.')
if __name__=='__main__':
    result=measure()
    Path(sys.argv[1]).write_text(json.dumps(result,indent=2)+'\n')
    print('baseline',result['results'][0]['passed'],'/',3,'selected compiled killed',len(result['results'])-1)
