#!/usr/bin/env python3
"""Prove the two adapter routes are live by perturbing actual native output. This is NOT a source mutation."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

HERE=Path(__file__).resolve().parent
WRAPPER="""#!/usr/bin/env python3
import json,os,subprocess,sys
data=sys.stdin.buffer.read(); req=json.loads(data)
out=json.loads(subprocess.check_output([os.environ['REAL_NATIVE_PROBE']],input=data))
if req['op']=='detect' and out.get('language')=='go':
    out['language']=None
if req['op']=='extract' and out.get('facts',{}).get('language')=='xml':
    f=out['facts'];f['nodes']=[n for n in f['nodes'] if n['kind']!='method']
print(json.dumps(out))
"""


def run(upstream,probe):
    with tempfile.TemporaryDirectory() as work:
        root=Path(work);wrapper=root/"probe.py";wrapper.write_text(WRAPPER);wrapper.chmod(0o700)
        receipt=root/"counterfactual.json"
        r=subprocess.run([sys.executable,HERE/"run_extraction.py","--upstream",upstream,
                          "--probe",wrapper,"--out",receipt,"--strict"],capture_output=True,text=True,
                         env=dict(os.environ,REAL_NATIVE_PROBE=str(probe.resolve())),timeout=180)
        if r.returncode==0 or "native body differences" not in r.stderr:raise ValueError(r.stdout+r.stderr)
        x=json.loads(receipt.read_text())
        delta=[c for c in x["cases"] if c["rust"]["status"]!="passed"]
        if x["reference_passed"]!=x["total"] or not any(c["title"].endswith("should detect Go files") for c in delta):
            raise ValueError("detector control did not reach a real original assertion")
        if not any(c["file"]=="mybatis-extractor-robustness.test.ts" for c in delta):
            raise ValueError("XML node control did not reach a real original assertion")
        if any(c["file"]!="mybatis-extractor-robustness.test.ts" and not c["title"].endswith("should detect Go files") for c in delta):
            raise ValueError("unrelated body failed")
        with probe.open("rb") as f: sha=hashlib.file_digest(f,"sha256").hexdigest()
        return {"real_probe_sha256":sha,"wrapper_sha256":x["probe_sha256"],
                "scope":"Transport sensitivity control only: original extractor still runs; this wrapper changes its returned Go detection and drops XML method nodes. Not a source mutation or a candidate result.",
                "reference_passed":x["reference_passed"],"native_control_passed":x["native_passed"],"total":x["total"],
                "strict_failed":True,"affected_titles":[c["title"] for c in delta]}


if __name__=="__main__":
    p=argparse.ArgumentParser(description=__doc__);p.add_argument("--probe",type=Path,required=True)
    p.add_argument("--upstream",type=Path,required=True);p.add_argument("--out",type=Path,required=True)
    a=p.parse_args();a.out.write_text(json.dumps(run(a.upstream,a.probe),indent=2,ensure_ascii=False)+"\n")
