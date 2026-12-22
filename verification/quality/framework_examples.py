#!/usr/bin/env python3
"""Compare cross-file framework dispatch on inert fixtures (no Ruby/Python/Nix code is run)."""
import argparse,json,os,sqlite3,subprocess,tempfile
from pathlib import Path
PIN="0be8aa41994daa80a3f2262bed4c6ff12dc4494b"
FIX={
"app/workers/settlement.rb":"class SettlementJob\n  include Sidekiq::Job\n  def perform(invoice)\n  end\nend\n",
"app/submit.rb":"class Billing\n  def queue_bill(invoice)\n    SettlementJob.perform_async(invoice)\n  end\nend\n",
"tasks.py":"from celery import shared_task\n\n@shared_task\ndef save_receipt(order):\n    return order\n",
"service.py":"from tasks import save_receipt\n\ndef file_order(order):\n    save_receipt.delay(order)\n",
"modules/options.nix":"{ lib, ... }: { options.company.billing.jobs = lib.mkOption { default = {}; }; }\n",
"modules/app.nix":"{ config, lib, ... }: { config = lib.mkIf config.services.pay.enable { company.billing.jobs.invoice = { enabled = true; }; }; }\n",
}
CASES={
 "Sidekiq enqueue -> declared job method":["app/submit.rb","queue_bill","app/workers/settlement.rb","perform"],
 "Celery delay -> decorated task":["service.py","file_order","tasks.py","save_receipt"],
 "Nix option write -> declared option":["modules/app.nix","company.billing.jobs.invoice","modules/options.nix","options.company.billing.jobs"],
}
def facts(db,port):
 with sqlite3.connect(db.resolve().as_uri()+'?mode=ro',uri=True) as conn:
  q=("SELECT s.path,s.name,t.path,t.name,e.kind FROM edge e JOIN node s ON e.src=s.id JOIN node t ON t.id=e.dst"
     if port else "SELECT s.file_path,s.name,t.file_path,t.name,e.kind FROM edges e JOIN nodes s ON e.source=s.id JOIN nodes t ON e.target=t.id")
  rows=list(conn.execute(q))
 return {name:sorted(set(r[-1] for r in rows if list(r[:-1])==pair))for name,pair in CASES.items()}
def main():
 p=argparse.ArgumentParser(description=__doc__);p.add_argument('upstream',type=Path);p.add_argument('binary',type=Path);a=p.parse_args()
 up=a.upstream.resolve();b=a.binary.resolve()
 assert subprocess.check_output(['git','-C',up,'rev-parse','HEAD'],text=True).strip()==PIN
 with tempfile.TemporaryDirectory() as w:
  w=Path(w);h=w/'home';h.mkdir();src=w/'fixture';src.mkdir()
  for n,s in FIX.items():f=src/n;f.parent.mkdir(exist_ok=True,parents=True);f.write_text(s)
  env=dict(os.environ,HOME=str(h),XDG_CONFIG_HOME=str(h),SPANNERCG_NO_DAEMON="1",SPANNERCG_WORKERS="2",SPANNERCG_KERNEL="0")
  db=w/'rust.sqlite'
  subprocess.run([b,'--db',db,'--repo','billing','index',src],check=True,capture_output=True,env=env)
  subprocess.run(['node',up/'dist/bin/codegraph.js','index',src,'--quiet'],check=True,capture_output=True,env=env)
  o=facts(src/'.spannercg/spannercg.db',False);n=facts(db,True)
  assert all(o.values()),o
  print(json.dumps({'upstream':PIN,'meaning':'Same exact endpoint units, natural file + symbol names. Empty list = no corresponding edge. One small positive per pattern, not a population-wide coverage rate.','cases':CASES,'upstream_edges':o,'rust_edges':n},indent=2))
if __name__=='__main__':main()
