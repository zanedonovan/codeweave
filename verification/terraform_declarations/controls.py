#!/usr/bin/env python3
"""Real, local-only CLI snapshots. No fixture or Terraform program is executed."""
from pathlib import Path
import argparse,hashlib,json,sqlite3,subprocess,tempfile
H=Path(__file__).resolve().parent
def sha(p):return hashlib.sha256(p.read_bytes()).hexdigest()
ADAPTER='cloudposse/stack-config/yaml//modules/remote-state'
C='components/terraform/eks/main.tf'
P='components/terraform/net/outputs.tf'
def run(cli,legacy):
 with tempfile.TemporaryDirectory() as w:
    w=Path(w);root=w/'src';db=w/'current.db'
    def write(path,s):p=root/path;p.parent.mkdir(parents=True,exist_ok=True);p.write_text(s)
    def body(source=ADAPTER,component='"net"'):
        return f'module "vpc" {{\n source = "{source}"\n component = {component}\n}}\noutput "reported" {{ value = module.vpc.outputs.answer }}\n'
    def graph(db,cmd):
        reply=json.loads(subprocess.check_output([cli,'--db',db,'--repo','proof',cmd,root,'--json'],timeout=45))
        with sqlite3.connect(f'file:{db}?mode=ro',uri=True)as c:
            assert not c.execute('SELECT 1 FROM file WHERE source IS NOT NULL').fetchone()
            rows=[json.loads(s) for s, in c.execute('SELECT data FROM file ORDER BY path')]
        ns={n['id']:(f['path'],n['kind'],n['qualifiedName']) for f in rows for n in f['nodes']}
        edges=sorted((ns[e['source']],ns[e['target']],e['kind'],e['line'],e['column'],json.dumps(e['metadata'],sort_keys=True))
                     for f in rows for e in f['edges'] if e['source']in ns and e['target']in ns)
        refs=sorted((f['path'],r['referenceName']) for f in rows for r in f['references'])
        return dict(nodes=sorted(ns.values()),edges=edges,refs=refs),reply
    def publication(cmd='sync'):
        g,r=graph(db,cmd);fresh=w/'fresh.db'
        if fresh.exists():fresh.unlink()
        assert g==graph(fresh,'index')[0]
        return g
    def points(g):
        return [(a,b,json.loads(m))for a,b,k,l,c,m in g['edges'] if a==(C,'variable','output.reported') and b[2]=='output.answer' and k=='references']
    write(P,'output "answer" { value = "static-fixture" }')
    write(C,body())
    write('expr.tf','''module "expr" {
 source = var.flag ? "./child" : "./decoy"
}
module "valid" { source = "./child" }
provider "bad" { alias = trim("east") }
provider "ok" { alias = "east" }
''')
    write('child/main.tf','output "v" { value = 2 }')
    write('decoy/main.tf','output "v" { value = 3 }')
    write('shared.tf','module "empty" {} module "name" { source = "./decoy" }\n'
       'output "x" { value = module.empty.v }\n')
    origin=publication('index');assert len(points(origin))==1 and points(origin)[0][1][0]==P
    if not legacy:assert points(origin)[0][2]==dict(basis='terraform-remote-output-candidate',stateVerified=False,inputsEvaluated=False)
    assert (('expr.tf','module.expr:file')in origin['refs'])==legacy
    assert (('expr.tf','namespace','provider.bad.east')in origin['nodes'])==legacy
    assert ('expr.tf','namespace','provider.ok.east')in origin['nodes'] and ('expr.tf','module.valid:file')in origin['refs']
    wrong=[(a,b) for a,b,*_ in origin['edges'] if a==('shared.tf','variable','output.x') and b==('decoy/main.tf','variable','output.v')]
    assert bool(wrong)==legacy,wrong
    assert publication()==origin
    results={}
    for name,value,comp,expect in [('counterfeit-registry','vendor/other/test//modules/remote-state','"net"',legacy),('local-lookalike','./remote-state','"net"',legacy),('missing-component',ADAPTER,'var.missing',False),('invalid-component',ADAPTER,'".."',False),('literal-restore',ADAPTER,'"net"',True)]:
        write(C,body(value,comp));g=publication();found=points(g);assert bool(found)==expect,(name,found)
        results[name]=len(found)
    decoy='legacy/net/outputs.tf';write(decoy,'output "answer" { value = "decoy" }')
    assert not points(publication())
    (root/P).unlink();assert bool(points(publication()))==legacy
    (root/decoy).unlink();write(P,'output "answer" { value = "static-fixture" }')
    assert publication()==origin
    return dict(cli_sha256=sha(cli),script_sha256=sha(Path(__file__)),probes=results,
                duplicate_output_abstained=True,unrelated_layout_only_retained=legacy,
                same_line_empty_header_borrowed_other_source=legacy,bogus_alias_materialized=legacy,dynamic_path_recorded_as_literal=legacy,
                cold_warm_sync_fresh_identical=True,no_source_retention=True,
                ordinary_endpoint=points(origin)[0],terraform_runtime='not invoked')
if __name__=='__main__':
    a=argparse.ArgumentParser();a.add_argument('cli',type=Path);a.add_argument('out',type=Path);a.add_argument('--legacy',action='store_true');p=a.parse_args();p.out.write_text(json.dumps(run(p.cli.resolve(),p.legacy),indent=2)+'\n')
