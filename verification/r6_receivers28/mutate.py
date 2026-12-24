#!/usr/bin/env python3
"""Compile selected source-certificate faults against the exact existing native R grammar."""
import argparse
import hashlib
import json
from pathlib import Path
import re
import subprocess
import tempfile

ROOT=Path(__file__).resolve().parents[2]
SUBJECT=ROOT/'crates/indexer/src/r6_receivers.rs'
TEST=r"""
#[cfg(test)]
mod tests {
    use super::*;
    const SRC:&str="Logger <- R6::R6Class(\"Logger\", public = list(log = function() 1))\nuse <- function() { lg <- Logger$new(); lg$log() }\n";
    fn parse(s:&str)->tree_sitter::Tree{
        let mut p=Parser::new();
        p.set_language(&cg_kernel::grammar_for("r").unwrap()).unwrap();
        let t=p.parse(s,None).unwrap();
        assert!(!t.root_node().has_error(),"{}",t.root_node().to_sexp());
        t
    }
    fn recognized(s:&str)->bool{
        source_sites(parse(s).root_node(),s).is_some_and(|x|x.len()==1)
    }
    #[test]fn positive(){assert!(recognized(SRC));}
    #[test]fn explicit_exported_namespace(){assert!(!recognized(&SRC.replace("R6::R6Class","R6:::R6Class")));}
    #[test]fn niladic_missing_slot(){assert!(!recognized(&SRC.replace("lg$log()","lg$log(,)")));}
    #[test]fn ordinary_local_assignment(){assert!(!recognized(&SRC.replace("lg <-","lg <<-")));}
    #[test]fn mutation_escape(){
        let src="Logger$set(\"public\", \"log\", function()2, overwrite=TRUE)";
        let mut counts=BTreeMap::new();let mut escapes=BTreeSet::new();
        census(parse(src).root_node(),src,&mut counts,&mut escapes).unwrap();
        assert!(escapes.contains("Logger"));
    }
}
"""
FAULTS=[
    ('trust_internal_namespace','&& op(n, src) == Some("::")','&& matches!(op(n, src), Some("::" | ":::"))','explicit_exported_namespace'),
    ('treat_missing_argument_slots_as_niladic','let mut iter = kids(list).peekable();','let mut iter = kids(list).filter(|n| n.kind()!="comma" || field(n.parent().unwrap(),"argument").is_some()).peekable();','niladic_missing_slot'),
    ('treat_superassignment_as_local','op(n, src)? == "<-"','matches!(op(n, src)?, "<-" | "<<-")','ordinary_local_assignment'),
    ('ignore_generator_escape','        _ => true,\n    }\n}\nfn census(', '        _ => false,\n    }\n}\nfn census(', 'mutation_escape'),
]

def sha(p):
    return hashlib.sha256(p.read_bytes()).hexdigest()


def run(kernel, treesitter, target):
    full=SUBJECT.read_text()
    # Actual source certificate/census portion. Exclude only the downstream
    # GraphFile bridge and its otherwise-unused graph type import.
    body=full[:full.index("#[derive(Default)]\npub(crate) struct Bridge")]
    body=body.replace("use cg_core::{Edge, GraphFile, Reference};\n","",1)
    dependencies=sorted({x.parent for x in target.rglob('*.rlib')})
    assert kernel.parent in dependencies and treesitter.parent in dependencies
    cmd=['rustc','--edition=2021','--test','-C','debuginfo=0','--extern',f'cg_kernel={kernel}',
         '--extern',f'tree_sitter={treesitter}']
    for dep in dependencies:
        cmd.extend(['-L',f'dependency={dep}'])
    with tempfile.TemporaryDirectory()as d:
        w=Path(d);source=w/'main.rs';exe=w/'test'
        def tests(b):
            source.write_text(b+TEST)
            p=subprocess.run([*cmd,source,'-o',exe],capture_output=True,text=True,timeout=120)
            assert p.returncode==0,p.stderr[-2000:]
            return subprocess.run([exe],capture_output=True,text=True,timeout=60)
        baseline=tests(body)
        assert baseline.returncode==0 and '5 passed;'in baseline.stdout,baseline.stdout+baseline.stderr
        results=[]
        for fault,old,new,name in FAULTS:
            assert body.count(old)==1,(fault,'reviewed exact source anchor changed')
            r=tests(body.replace(old,new,1))
            failures=re.findall(r'^test (\S+) \.\.\. FAILED$',r.stdout,re.M)
            assert r.returncode!=0 and failures==['tests::'+name],(fault,r.stdout,r.stderr)
            results.append(dict(fault=fault,status='killed',test=name))
    return dict(subject_sha256=sha(SUBJECT),driver_sha256=sha(Path(__file__)),
                kernel_rlib_sha256=sha(kernel),tree_sitter_rlib_sha256=sha(treesitter),
                lock_sha256=sha(ROOT/'Cargo.lock'),rustc=subprocess.check_output(['rustc','--version'],text=True).strip(),
                baseline_tests=5,mutants=results,
                scope='actual production R6 literal structural source certificate and binding census, pinned native R grammar; graph publication not mutated, no whole-project mutation percentage')


if __name__=='__main__':
    a=argparse.ArgumentParser(description=__doc__)
    for k in ('kernel','tree_sitter','target','output'):
        a.add_argument(k,type=Path)
    p=a.parse_args();d=run(p.kernel.resolve(),p.tree_sitter.resolve(),p.target.resolve())
    p.output.write_text(json.dumps(d,indent=2)+'\n')
    print(f"{len(d['mutants'])} selected compiling R6 source guards killed")
