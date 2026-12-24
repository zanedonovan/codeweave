"""Exact prior product observations for the two pinned flow bodies and EventBus body."""
import argparse
import hashlib
import json
import os
import subprocess
import tempfile
from pathlib import Path

FILES = {
    "pipeline.ts": "export function stepOne() { return stepTwo(); }\nexport function stepTwo() { return stepThree(); }\nexport function stepThree() { return 3; }",
    "bus.ts": "type Handler = (p: unknown) => void;\nexport class EventBus {\n  private listeners: Record<string, Handler[]> = {};\n  on(event: string, fn: Handler) { (this.listeners[event] ??= []).push(fn); }\n  emit(event: string, payload: unknown) { for (const fn of this.listeners[event] ?? []) fn(payload); }\n}\nexport const bus = new EventBus();",
    "billing.ts": "import { bus } from './bus';\nexport function settleInvoice(payload: unknown) { return payload; }\nbus.on('invoice.settled', settleInvoice);",
    "checkout.ts": "import { bus } from './bus';\nexport function completeCheckout(order: unknown) {\n  bus.emit('invoice.settled', order);\n}",
}

def sha(p):
    return hashlib.sha256(Path(p).read_bytes()).hexdigest()

def main(cli, tsc, out):
    env = dict(os.environ, LLVM_PROFILE_FILE="/dev/null", DO_NOT_TRACK="1")
    with tempfile.TemporaryDirectory() as work:
        w = Path(work)
        project = w / "project"; project.mkdir()
        for path, body in FILES.items():
            (project / path).write_text(body)
        build = w / "js"
        subprocess.run(["node", tsc, "--strict", "--target", "ES2022", "--module", "commonjs", "--outDir", build, *FILES], cwd=project, check=True, env=env, capture_output=True)
        # Original handler has no side effect. A separately authored observer
        # proves the same exported singleton dispatches the actual payload.
        script = "const {bus}=require('./bus'); require('./billing'); const {completeCheckout}=require('./checkout'); const order={id:1}; let got; bus.on('invoice.settled', v=>got=v); completeCheckout(order); if(got!==order) throw Error('different payload'); const {stepOne}=require('./pipeline'); if(stepOne()!==3) throw Error('wrong chain');"
        subprocess.run(["node", "-e", script], cwd=build, env=env, check=True, capture_output=True)
        db = w / "graph.db"
        def run(*args, json_result=False):
            r = subprocess.run([cli, "--db", db, "--repo", "demo", *args], cwd=w, env=env, capture_output=True, text=True, check=True)
            return json.loads(r.stdout) if json_result else r.stdout
        run("index", project, "--store-source")
        flow = run("explore", "stepOne", "stepThree", json_result=True)
        fm = run("explore", "--markdown", "stepOne", "stepThree")
        event = run("explore", "completeCheckout", "settleInvoice", json_result=True)
        em = run("explore", "--markdown", "completeCheckout", "settleInvoice")
        def pairs(x):
            names = {(n['repo'],n['id']):n['name'] for n in x['nodes']}
            return sorted([names.get((e['from']['repo'],e['from']['id'])),names.get((e['to']['repo'],e['to']['id'])),e['kind']] for e in x['edges'])
        result = {"cli_sha256":sha(cli),"typescript_version":subprocess.check_output(["node",tsc,"--version"],text=True).strip(),"source_sha256":{p:hashlib.sha256(v.encode()).hexdigest() for p,v in FILES.items()},"compiler_accepted":True,"runtime_observer_passed":True,"flow":{"edges":pairs(flow),"typed_witness": "staticFlow" in flow,"markdown_flow":"**Flow" in fm},"event":{"edges":pairs(event),"typed_witness":"eventDispatch" in event,"markdown_link":"**Dynamic-dispatch links among your symbols" in em,"literal_key":"invoice.settled" in em}}
        assert ['stepOne','stepTwo','calls'] in result['flow']['edges'] and ['stepTwo','stepThree','calls'] in result['flow']['edges']
        assert not result['flow']['typed_witness'] and not result['flow']['markdown_flow']
        assert not result['event']['typed_witness'] and not result['event']['markdown_link']
        out.write_text(json.dumps(result,indent=2)+'\n')
        print(json.dumps(result,indent=2))

if __name__ == '__main__':
    parser=argparse.ArgumentParser(description=__doc__); parser.add_argument('cli',type=Path); parser.add_argument('tsc',type=Path); parser.add_argument('out',type=Path); args=parser.parse_args(); main(args.cli.resolve(),args.tsc.resolve(),args.out.resolve())
