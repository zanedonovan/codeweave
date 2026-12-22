#!/usr/bin/env python3
"""Independent end-to-end Nix/Terraform fixture (only parsed, never evaluated or applied)."""
import argparse,json,os,sqlite3,subprocess,tempfile
from pathlib import Path
F={
'default.nix':"""{ lib ? {} }:
let
  helpers = import ./helpers.nix;
  twice = x: helpers.bump (helpers.bump x);
in {
  result = twice 4;
  literal = "import ./phantom.nix";
}
""",
'helpers.nix':"""{
  bump = x: x + 1;
  greeting = "Привет";
}
""",
'net/main.tf':"""variable "label" { type = string }
locals {
  banner = "invoice-${var.label}"
}
module "child" {
  source = "./child"
  tag = local.banner
}
output "visible" { value = module.child.message }
""",
'net/child/vars.tf':"""variable "tag" { type = string }
output "message" { value = var.tag }
""",
'net/staging.tfvars':'''label = "example-team"
# This comment does not declare: resource "phony" "never" {}
''',
'analytics/main.tofu':'''variable "label" { type = string }
output "visible" { value = var.label }
''',
}
def graph(path,rust):
    c=sqlite3.connect(path.resolve().as_uri()+'?mode=ro',uri=True)
    if rust:
        ns='select id,path,kind,name,start_line,end_line from node'
        ed='select src,dst,kind,line from edge'
        fs='select path from file'
    else:
        ns='select id,file_path,kind,name,start_line,end_line from nodes'
        ed='select source,target,kind,line from edges'
        fs='select path from files'
    n={x[0]:tuple(x[1:]) for x in c.execute(ns)}
    s={(n[a],k,n[b],line or 0) for a,b,k,line in c.execute(ed)}
    f={x[0] for x in c.execute(fs)}
    return f,set(n.values()),s
def run():
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('upstream',type=Path);p.add_argument('--binary',type=Path);p.add_argument('--workdir',type=Path)
    a=p.parse_args();up=a.upstream.resolve();bin=a.binary and a.binary.resolve()
    temp=tempfile.TemporaryDirectory() if not a.workdir else None
    d=Path(temp.name) if temp else a.workdir.resolve();d.mkdir(exist_ok=True,parents=True)
    env={**os.environ,'HOME':str(d/'home'),'XDG_CONFIG_HOME':str(d/'home'),'SPANNERCG_KERNEL':'0','SPANNERCG_NO_DAEMON':'1','SPANNERCG_WORKERS':'2'}
    assert subprocess.check_output(['git','-C',up,'rev-parse','HEAD'],text=True).strip()=='0be8aa41994daa80a3f2262bed4c6ff12dc4494b'
    (d/'home').mkdir(exist_ok=True)
    facts={}
    for port in ['upstream','rust'] if bin else ['upstream']:
        root=d/port;root.mkdir(exist_ok=True)
        for f,source in F.items():
            dest=root/f;dest.parent.mkdir(exist_ok=True,parents=True);dest.write_text(source)
        if port=='upstream':
            subprocess.run(['node',up/'dist/bin/codegraph.js','index',root,'--quiet'],env=env,stdout=subprocess.PIPE,check=True)
            facts[port]=graph(root/'.spannercg/spannercg.db',False)
        else:
            db=d/'port.sqlite'
            subprocess.run([bin,'--db',db,'--repo','iac','index',root],stdout=subprocess.PIPE,check=True)
            facts[port]=graph(db,True)
    result={'fixture':'6 authored files: 2 Nix, Terraform .tf/.tfvars and OpenTofu .tofu; two same-named unrelated variables in different module roots. No code ran.'}
    def parts(t):return {'files':sorted(t[0]),'nodes':len(t[1]),'edge_sites':len(t[2]),'node_examples':sorted(t[1])[:40]}
    result['upstream']=parts(facts['upstream'])
    if bin:
        old=facts['upstream'];new=facts['rust'];result['rust']=parts(new)
        for i,k in enumerate(['files','nodes','edge_sites']):
            result[k]={'common':len(old[i]&new[i]),'upstream_only':len(old[i]-new[i]),'rust_only':len(new[i]-old[i]),'upstream_only_examples':sorted(old[i]-new[i])[:12],'rust_only_examples':sorted(new[i]-old[i])[:12]}
        assert old[0]==set(F)==new[0],result
        assert any(p=='helpers.nix' and n=='bump' for p,k,n,l,e in new[1]),result
        assert not any('phony' in n for p,k,n,l,e in new[1]),result
    print(json.dumps(result,ensure_ascii=False,indent=2))
if __name__=='__main__':run()
