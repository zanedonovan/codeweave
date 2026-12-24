#!/usr/bin/env python3
"""Selected compiling faults in actual Swift source certificate/census, no graph stubs."""
import argparse,json,re,subprocess,tempfile
from pathlib import Path
from fixtures import sha
ROOT=Path(__file__).resolve().parents[2]
P=ROOT/'crates/indexer/src/nominal_chains.rs'
SW=ROOT/'crates/indexer/src/nominal_chains/swift.rs'
LOC=ROOT/'crates/indexer/src/nominal_chains/swift/local.rs'
SITES=ROOT/'crates/indexer/src/factory_sites.rs'
TEST=r'''
#[cfg(test)] mod tests {
 use super::*;
 use tree_sitter::Parser;
 const SRC:&str="class Logger { func log() -> Int { return 1 } }\nfunc use() -> Int { let lg = Logger(); return lg.log() }\n";
 fn tree(s:&str)->tree_sitter::Tree {let mut p=Parser::new();p.set_language(&cg_kernel::grammar_for("swift").unwrap()).unwrap();let t=p.parse(s,None).unwrap();assert!(!t.root_node().has_error(),"{}",t.root_node().to_sexp());t}
 fn recognized(s:&str)->bool { let t=tree(s); let root=t.root_node(); let caller=kids(root).find(|n|n.kind()=="function_declaration").unwrap(); local(root,caller,s).is_some() }
 #[test]fn positive(){assert!(recognized(SRC));}
 #[test]fn immutable(){assert!(!recognized(&SRC.replace("let lg","var lg")));}
 #[test]fn optional_nav(){assert!(!recognized(&SRC.replace("lg.log()","lg?.log()")));}
 #[test]fn constructor_args(){assert!(!recognized(&SRC.replace("= Logger()","= Logger(1)")));}
 #[test]fn tuple_binding(){let mut b=Bridge::default(); b.census(tree(SRC).root_node(),SRC).unwrap();let other="let (Logger, more) = (2,3)\n";b.census(tree(other).root_node(),other).unwrap();assert_eq!(b.names.get("Logger"),Some(&2));}
}
'''
FAULTS=[
 ('ignore-let-mutability','        || !token(*lett, "let")\n','', 'immutable'),
 ('accept-hidden-optional-navigation','''    let nodes: Vec<_> = syntax(n).collect();
    let [target, suffix] = nodes.as_slice() else {
        return None;
    };
    (*target == recv
        && syntax(*suffix)
            .map(|n| n.kind())
            .eq([".", "simple_identifier"]))
    .then_some((recv, member))''','    Some((recv,member))','optional_nav'),
 ('ignore-actual-constructor-arguments','        && syntax(args).map(|n| n.kind()).eq(["(", ")"])','        && true', 'constructor_args'),
 ('omit-tuple-bound-identifier-census','for k in kids(n).filter(|v| v.kind() == "simple_identifier") {','for k in f(n,"bound_identifier") {','tuple_binding'),
]
def source(local):
    # Compile only actual production structural source/census functions and
    # their upstream helpers, omitting raw GraphFile binding and unrelated language modules.
    parent=P.read_text().split('#[derive(Default)]\npub(crate) struct Bridge',1)[0]
    for line in ['mod csharp;\n','mod dart;\n','mod ruby;\n','mod swift;\n','use cg_core::{Edge, GraphFile, Reference};\n']:
        assert parent.count(line)==1;parent=parent.replace(line,'',1)
    swift=SW.read_text().split('pub(super) fn scan(',1)[0];assert swift.count('pub(super) mod local;\n')==1;swift=swift.replace('pub(super) mod local;\n','',1)
    local=local.split('    pub(in crate::nominal_chains) fn scan(',1)[0]
    for line in ['use crate::factory_sites::Sites;\n','    proposals: BTreeMap<String, Vec<(Edge, String, String)>>,\n']:
        assert local.count(line)==1;local=local.replace(line,'',1)
    local+='}\n'
    helpers=SITES.read_text();helpers=helpers[helpers.index('pub fn exact_one'):helpers.index('pub fn tree(')]
    return 'mod factory_sites {\n'+helpers+'}\nmod nominal_chains {\n'+parent+'\nmod swift {\n'+swift+'\nmod local {\n'+local+TEST+'\n}\n}\n}\n'
def run(kernel,treesitter,target):
    subject=LOC.read_text();deps=sorted({x.parent for x in target.rglob('*.rlib')});assert kernel.parent in deps and treesitter.parent in deps
    cmd=['rustc','--edition=2021','--test','-C','debuginfo=0','--extern',f'cg_kernel={kernel}','--extern',f'tree_sitter={treesitter}']
    for dep in deps:cmd.extend(['-L',f'dependency={dep}'])
    with tempfile.TemporaryDirectory()as d:
        w=Path(d);src=w/'main.rs';exe=w/'test'
        def tests(b):
            src.write_text(source(b));p=subprocess.run([*cmd,src,'-o',exe],capture_output=True,text=True,timeout=120);assert p.returncode==0,p.stderr[-3000:]
            return subprocess.run([exe],capture_output=True,text=True,timeout=60)
        base=tests(subject);assert base.returncode==0 and '5 passed;'in base.stdout,base.stdout+base.stderr
        mutations=[]
        for fault,old,new,name in FAULTS:
            assert subject.count(old)==1,(fault,'reviewed mutation anchor changed');p=tests(subject.replace(old,new,1)); failures=re.findall(r'^test (\S+) \.\.\. FAILED$',p.stdout,re.M)
            assert p.returncode!=0 and failures==['nominal_chains::swift::local::tests::'+name],(fault,p.stdout,p.stderr)
            mutations.append(dict(fault=fault,status='killed',test=name))
    return dict(subject_sha256={str(x.relative_to(ROOT)):sha(x)for x in (P,SW,LOC,SITES)},driver_sha256=sha(Path(__file__)),kernel_rlib_sha256=sha(kernel),tree_sitter_rlib_sha256=sha(treesitter),lock_sha256=sha(ROOT/'Cargo.lock'),rustc=subprocess.check_output(['rustc','--version'],text=True).strip(),baseline_tests=5,mutants=mutations,scope='selected compiled actual Swift structural source proof and project census; graph publication not mutated; unrelated language and raw binding code omitted')
if __name__=='__main__':
    a=argparse.ArgumentParser(description=__doc__)
    for k in ('kernel','tree_sitter','target','output'):a.add_argument(k,type=Path)
    p=a.parse_args();d=run(p.kernel.resolve(),p.tree_sitter.resolve(),p.target.resolve());p.output.write_text(json.dumps(d,indent=2)+'\n');print(f"{len(d['mutants'])} selected compiling Swift source guards killed")
